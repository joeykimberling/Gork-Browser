//! Non-blocking WinHTTP fetch for Live Folders. Runs only after an explicit Refresh click.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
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

struct HttpHandles {
    session: isize,
    connect: isize,
    request: isize,
}

pub struct LiveFolderFetch {
    cancel: Arc<AtomicBool>,
    handles: Arc<Mutex<HttpHandles>>,
    join: Option<JoinHandle<()>>,
}

impl LiveFolderFetch {
    pub fn start(hwnd: HWND, folder_id: u64, url: String) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        let handles = Arc::new(Mutex::new(HttpHandles {
            session: 0,
            connect: 0,
            request: 0,
        }));
        let flag = cancel.clone();
        let shared = handles.clone();
        let hwnd_bits = hwnd.0 as isize;
        let join = thread::spawn(move || {
            let hwnd = HWND(hwnd_bits as *mut _);
            match fetch_feed(&url, &flag, &shared) {
                Ok(body) => {
                    let payload = Box::new(LiveFolderPayload { folder_id, body });
                    let raw = Box::into_raw(payload);
                    unsafe {
                        if PostMessageW(hwnd, WM_LIVE_FOLDER_DONE, WPARAM(0), LPARAM(raw as isize))
                            .is_err()
                        {
                            drop(Box::from_raw(raw));
                        }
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
            handles,
            join: Some(join),
        }
    }

    pub fn cancel(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        close_shared_handles(&self.handles);
        // Detach: closing the WinHTTP handles unblocks the worker. Joining here
        // would stall the UI thread until the receive timeout.
        let _ = self.join.take();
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

fn fetch_feed(
    endpoint: &str,
    cancel: &AtomicBool,
    handles: &Mutex<HttpHandles>,
) -> Result<String, String> {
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
        store_handle(handles, |slot| slot.session = session as isize);
        let _ = WinHttpSetTimeouts(session, 4000, 4000, 4000, 8000);
        if cancel.load(Ordering::SeqCst) {
            close_shared_handles(handles);
            return Err("cancelled".into());
        }
        let connect = WinHttpConnect(
            session,
            windows::core::PCWSTR::from_raw(wide(&url.host).as_ptr()),
            url.port,
            0,
        );
        if connect.is_null() {
            close_shared_handles(handles);
            return Err("WinHttpConnect failed".into());
        }
        store_handle(handles, |slot| slot.connect = connect as isize);
        let request = WinHttpOpenRequest(
            connect,
            windows::core::PCWSTR::from_raw(wide("GET").as_ptr()),
            windows::core::PCWSTR::from_raw(wide(&url.path).as_ptr()),
            windows::core::PCWSTR::null(),
            windows::core::PCWSTR::null(),
            std::ptr::null_mut(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            close_shared_handles(handles);
            return Err("WinHttpOpenRequest failed".into());
        }
        store_handle(handles, |slot| slot.request = request as isize);
        let sent = WinHttpSendRequest(request, None, None, 0, 0, 0);
        if sent.is_err() || WinHttpReceiveResponse(request, std::ptr::null_mut()).is_err() {
            close_shared_handles(handles);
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
            close_shared_handles(handles);
            return Err(format!("feed GET returned HTTP {status}"));
        }
        let mut body = Vec::new();
        loop {
            if cancel.load(Ordering::SeqCst) {
                close_shared_handles(handles);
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
                close_shared_handles(handles);
                return Err("feed read failed".into());
            }
            if read == 0 {
                break;
            }
            if body.len() + read as usize > MAX_FEED_BYTES {
                close_shared_handles(handles);
                return Err("feed is too large".into());
            }
            body.extend_from_slice(&buf[..read as usize]);
        }
        close_shared_handles(handles);
        String::from_utf8(body).map_err(|_| "feed is not UTF-8".into())
    }
}

fn store_handle(handles: &Mutex<HttpHandles>, update: impl FnOnce(&mut HttpHandles)) {
    if let Ok(mut slot) = handles.lock() {
        update(&mut slot);
    }
}

fn close_shared_handles(handles: &Mutex<HttpHandles>) {
    let Ok(mut slot) = handles.lock() else {
        return;
    };
    unsafe {
        if slot.request != 0 {
            let _ = WinHttpCloseHandle(slot.request as *mut _);
            slot.request = 0;
        }
        if slot.connect != 0 {
            let _ = WinHttpCloseHandle(slot.connect as *mut _);
            slot.connect = 0;
        }
        if slot.session != 0 {
            let _ = WinHttpCloseHandle(slot.session as *mut _);
            slot.session = 0;
        }
    }
}

struct ParsedUrl {
    host: String,
    port: u16,
    path: String,
}

fn parse_url(endpoint: &str) -> Result<ParsedUrl, String> {
    let Some(rest) = endpoint.trim().strip_prefix("https://") else {
        return Err("feed URL must be https".into());
    };
    let (hostport, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = if let Some((h, p)) = hostport.split_once(':') {
        (h.to_string(), p.parse().unwrap_or(443))
    } else {
        (hostport.to_string(), 443)
    };
    if host.is_empty() {
        return Err("feed URL must be https".into());
    }
    Ok(ParsedUrl {
        host,
        port,
        path: format!("/{path}"),
    })
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
