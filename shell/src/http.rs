use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use gork_adblock::refresh_status_ok;
use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

static FETCH_ALIVE: AtomicBool = AtomicBool::new(true);
static FETCH_HANDLES: Mutex<Vec<isize>> = Mutex::new(Vec::new());

const MAX_GET_BYTES: usize = 4 * 1024 * 1024;
const MAX_FILTER_LIST_BYTES: usize = 8 * 1024 * 1024;

/// HTTPS/HTTP GET used only after an explicit user action.
#[allow(dead_code)]
pub fn get_text(endpoint: &str) -> Result<String, String> {
    get_text_capped(endpoint, MAX_GET_BYTES, false)
}

/// HTTPS-only GET for filter lists. Size-capped at 8 MiB. Never called automatically.
pub fn get_https_text(endpoint: &str) -> Result<String, String> {
    FETCH_ALIVE.store(true, Ordering::SeqCst);
    get_text_capped(endpoint, MAX_FILTER_LIST_BYTES, true)
}

pub fn cancel_https_fetches() {
    FETCH_ALIVE.store(false, Ordering::SeqCst);
    if let Ok(mut handles) = FETCH_HANDLES.lock() {
        for handle in handles.drain(..) {
            unsafe {
                let _ = WinHttpCloseHandle(handle as *mut _);
            }
        }
    }
}

pub fn https_fetch_alive() -> bool {
    FETCH_ALIVE.load(Ordering::SeqCst)
}

fn track_handle(handle: *mut std::ffi::c_void) {
    if handle.is_null() {
        return;
    }
    if let Ok(mut handles) = FETCH_HANDLES.lock() {
        handles.push(handle as isize);
    }
}

fn untrack_handle(handle: *mut std::ffi::c_void) {
    if handle.is_null() {
        return;
    }
    if let Ok(mut handles) = FETCH_HANDLES.lock() {
        handles.retain(|item| *item != handle as isize);
    }
}

fn close_tracked(handle: *mut std::ffi::c_void) {
    untrack_handle(handle);
    if !handle.is_null() {
        unsafe {
            let _ = WinHttpCloseHandle(handle);
        }
    }
}

fn get_text_capped(endpoint: &str, max_bytes: usize, https_only: bool) -> Result<String, String> {
    let url = parse_url(endpoint)?;
    if https_only && !url.https {
        return Err("filter list URLs must use https://".into());
    }
    if !https_fetch_alive() {
        return Err("adblock list GET cancelled".into());
    }
    unsafe {
        let session = WinHttpOpen(
            PCWSTR::from_raw(wide("GorkBrowser/0.1").as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".into());
        }
        track_handle(session);
        let _ = WinHttpSetTimeouts(session, 15_000, 15_000, 30_000, 30_000);
        let connect = WinHttpConnect(
            session,
            PCWSTR::from_raw(wide(&url.host).as_ptr()),
            url.port,
            0,
        );
        if connect.is_null() {
            close_tracked(session);
            return Err("WinHttpConnect failed".into());
        }
        track_handle(connect);
        let flags = if url.https {
            WINHTTP_FLAG_SECURE
        } else {
            windows::Win32::Networking::WinHttp::WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let request = WinHttpOpenRequest(
            connect,
            PCWSTR::from_raw(wide("GET").as_ptr()),
            PCWSTR::from_raw(wide(&url.path).as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null_mut(),
            flags,
        );
        if request.is_null() {
            close_tracked(connect);
            close_tracked(session);
            return Err("WinHttpOpenRequest failed".into());
        }
        track_handle(request);
        if https_only {
            let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP.to_ne_bytes();
            let _ = WinHttpSetOption(Some(request), WINHTTP_OPTION_REDIRECT_POLICY, Some(&policy));
        }
        if !https_fetch_alive() {
            close_tracked(request);
            close_tracked(connect);
            close_tracked(session);
            return Err("adblock list GET cancelled".into());
        }
        let sent = WinHttpSendRequest(request, None, None, 0, 0, 0);
        if sent.is_err() || WinHttpReceiveResponse(request, std::ptr::null_mut()).is_err() {
            close_tracked(request);
            close_tracked(connect);
            close_tracked(session);
            return Err("adblock list GET failed".into());
        }
        let mut status: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let queried = WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32).cast()),
            &mut size,
            std::ptr::null_mut(),
        );
        if queried.is_err() || !refresh_status_ok(status as u16) {
            close_tracked(request);
            close_tracked(connect);
            close_tracked(session);
            return Err(format!("adblock list GET returned HTTP {status}"));
        }
        let mut body = Vec::new();
        loop {
            if !https_fetch_alive() {
                close_tracked(request);
                close_tracked(connect);
                close_tracked(session);
                return Err("adblock list GET cancelled".into());
            }
            let mut buf = [0u8; 4096];
            let mut read = 0u32;
            if WinHttpReadData(
                request,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut read,
            )
            .is_err()
            {
                close_tracked(request);
                close_tracked(connect);
                close_tracked(session);
                return Err("adblock list read failed".into());
            }
            if read == 0 {
                break;
            }
            if body.len() + read as usize > max_bytes {
                close_tracked(request);
                close_tracked(connect);
                close_tracked(session);
                return Err("adblock list is too large".into());
            }
            body.extend_from_slice(&buf[..read as usize]);
        }
        close_tracked(request);
        close_tracked(connect);
        close_tracked(session);
        String::from_utf8(body).map_err(|_| "adblock list is not UTF-8".into())
    }
}

/// HTTPS/HTTP POST used only after an explicit Send click.
pub fn post_json(endpoint: &str, body: &str, bearer_token: Option<&str>) -> Result<u16, String> {
    let url = parse_url(endpoint)?;
    unsafe {
        let session = WinHttpOpen(
            PCWSTR::from_raw(wide("GorkBrowser/0.1").as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".into());
        }
        let connect = WinHttpConnect(
            session,
            PCWSTR::from_raw(wide(&url.host).as_ptr()),
            url.port,
            0,
        );
        if connect.is_null() {
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpConnect failed".into());
        }
        let flags = if url.https {
            WINHTTP_FLAG_SECURE
        } else {
            windows::Win32::Networking::WinHttp::WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let request = WinHttpOpenRequest(
            connect,
            PCWSTR::from_raw(wide("POST").as_ptr()),
            PCWSTR::from_raw(wide(&url.path).as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null_mut(),
            flags,
        );
        if request.is_null() {
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpOpenRequest failed".into());
        }
        let mut header = String::from("Content-Type: application/json\r\n");
        if let Some(token) = bearer_token {
            if !token.is_empty() {
                header.push_str("Authorization: Bearer ");
                header.push_str(token);
                header.push_str("\r\n");
            }
        }
        let headers = wide(&header);
        let bytes = body.as_bytes();
        let sent = WinHttpSendRequest(
            request,
            Some(&headers[..headers.len() - 1]),
            Some(bytes.as_ptr() as *const _),
            bytes.len() as u32,
            bytes.len() as u32,
            0,
        );
        if sent.is_err() || WinHttpReceiveResponse(request, std::ptr::null_mut()).is_err() {
            let _ = WinHttpCloseHandle(request);
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Err("feedback POST failed".into());
        }
        let mut status: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let _ = windows::Win32::Networking::WinHttp::WinHttpQueryHeaders(
            request,
            windows::Win32::Networking::WinHttp::WINHTTP_QUERY_STATUS_CODE
                | windows::Win32::Networking::WinHttp::WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32).cast()),
            &mut size,
            std::ptr::null_mut(),
        );
        let mut buf = [0u8; 64];
        let mut read = 0u32;
        let _ = WinHttpReadData(
            request,
            buf.as_mut_ptr().cast(),
            buf.len() as u32,
            &mut read,
        );
        let _ = WinHttpCloseHandle(request);
        let _ = WinHttpCloseHandle(connect);
        let _ = WinHttpCloseHandle(session);
        Ok(status as u16)
    }
}

struct ParsedUrl {
    https: bool,
    host: String,
    port: u16,
    path: String,
}

fn parse_url(endpoint: &str) -> Result<ParsedUrl, String> {
    let (https, rest) = if let Some(rest) = endpoint.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = endpoint.strip_prefix("http://") {
        (false, rest)
    } else {
        return Err("feedback endpoint must be http(s)".into());
    };
    let (hostport, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = if let Some((h, p)) = hostport.split_once(':') {
        (
            h.to_string(),
            p.parse().unwrap_or(if https { 443 } else { 80 }),
        )
    } else {
        (hostport.to_string(), if https { 443 } else { 80 })
    };
    Ok(ParsedUrl {
        https,
        host,
        port,
        path: format!("/{path}"),
    })
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn copy_to_clipboard(hwnd: windows::Win32::Foundation::HWND, text: &str) -> bool {
    use windows::Win32::Foundation::{HANDLE, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::System::Ole::CF_UNICODETEXT;

    unsafe {
        if OpenClipboard(hwnd).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * 2;
        let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, bytes) else {
            let _ = CloseClipboard();
            return false;
        };
        let ptr = GlobalLock(mem);
        if ptr.is_null() {
            let _ = CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr.cast(), wide.len());
        let _ = GlobalUnlock(mem);
        let _ = SetClipboardData(CF_UNICODETEXT.0 as u32, HANDLE(mem.0));
        let _ = CloseClipboard();
        let _ = HWND::default();
        true
    }
}
