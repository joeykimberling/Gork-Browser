//! Non-blocking WinHTTP fetch for Live Folders. Runs only after an explicit Refresh click.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const WM_LIVE_FOLDER_DONE: u32 = 0x8071;
pub const WM_LIVE_FOLDER_ERROR: u32 = 0x8072;
const MAX_FEED_BYTES: usize = 512 * 1024;

pub struct LiveFolderFetch {
    cancel: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl LiveFolderFetch {
    pub fn start(hwnd: HWND, folder_id: u64, url: String) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let hwnd_bits = hwnd.0 as isize;
        let join = thread::spawn(move || {
            let hwnd = HWND(hwnd_bits as *mut _);
            match fetch_feed(&url, &flag) {
                Ok(body) => {
                    let payload = Box::new(LiveFolderPayload { folder_id, body });
                    unsafe {
                        let _ = PostMessageW(
                            hwnd,
                            WM_LIVE_FOLDER_DONE,
                            WPARAM(0),
                            LPARAM(Box::into_raw(payload) as isize),
                        );
                    }
                }
                Err(_) => unsafe {
                    let _ = PostMessageW(
                        hwnd,
                        WM_LIVE_FOLDER_ERROR,
                        WPARAM(folder_id as usize),
                        LPARAM(0),
                    );
                },
            }
        });
        Self {
            cancel,
            join: Some(join),
        }
    }

    pub fn cancel(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for LiveFolderFetch {
    fn drop(&mut self) {
        self.cancel();
    }
}

pub struct LiveFolderPayload {
    pub folder_id: u64,
    pub body: String,
}

fn fetch_feed(endpoint: &str, cancel: &AtomicBool) -> Result<String, String> {
    if cancel.load(Ordering::SeqCst) {
        return Err("cancelled".into());
    }
    let url = parse_url(endpoint)?;
    unsafe {
        let session = WinHttpOpen(
            windows::core::PCWSTR::from_raw(wide("GorkBrowser/0.1").as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            windows::core::PCWSTR::null(),
            windows::core::PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".into());
        }
        let _ = WinHttpSetTimeouts(session, 4000, 4000, 4000, 8000);
        if cancel.load(Ordering::SeqCst) {
            let _ = WinHttpCloseHandle(session);
            return Err("cancelled".into());
        }
        let connect = WinHttpConnect(
            session,
            windows::core::PCWSTR::from_raw(wide(&url.host).as_ptr()),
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
            windows::core::PCWSTR::from_raw(wide("GET").as_ptr()),
            windows::core::PCWSTR::from_raw(wide(&url.path).as_ptr()),
            windows::core::PCWSTR::null(),
            windows::core::PCWSTR::null(),
            std::ptr::null_mut(),
            flags,
        );
        if request.is_null() {
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpOpenRequest failed".into());
        }
        let sent = WinHttpSendRequest(request, None, None, 0, 0, 0);
        if sent.is_err() || WinHttpReceiveResponse(request, std::ptr::null_mut()).is_err() {
            close_all(request, connect, session);
            return Err("feed GET failed".into());
        }
        let mut status: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let queried = WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            windows::core::PCWSTR::null(),
            Some((&mut status as *mut u32).cast()),
            &mut size,
            std::ptr::null_mut(),
        );
        if queried.is_err() || !(200..400).contains(&status) {
            close_all(request, connect, session);
            return Err(format!("feed GET returned HTTP {status}"));
        }
        let mut body = Vec::new();
        loop {
            if cancel.load(Ordering::SeqCst) {
                close_all(request, connect, session);
                return Err("cancelled".into());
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
                close_all(request, connect, session);
                return Err("feed read failed".into());
            }
            if read == 0 {
                break;
            }
            if body.len() + read as usize > MAX_FEED_BYTES {
                close_all(request, connect, session);
                return Err("feed is too large".into());
            }
            body.extend_from_slice(&buf[..read as usize]);
        }
        close_all(request, connect, session);
        String::from_utf8(body).map_err(|_| "feed is not UTF-8".into())
    }
}

unsafe fn close_all(
    request: *mut core::ffi::c_void,
    connect: *mut core::ffi::c_void,
    session: *mut core::ffi::c_void,
) {
    let _ = WinHttpCloseHandle(request);
    let _ = WinHttpCloseHandle(connect);
    let _ = WinHttpCloseHandle(session);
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
        return Err("feed URL must be http(s)".into());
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
