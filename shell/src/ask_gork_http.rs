use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use gork_core_types::ask_gork::{
    parse_non_streaming_response, AskMessage, SseParser, Utf8ChunkDecoder,
};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const WM_ASK_GORK_DELTA: u32 = 0x8063;
pub const WM_ASK_GORK_DONE: u32 = 0x8064;
pub const WM_ASK_GORK_ERROR: u32 = 0x8065;

pub struct AskGorkStream {
    cancel: Arc<AtomicBool>,
    request: Arc<Mutex<Option<isize>>>,
    join: Option<JoinHandle<()>>,
}

impl AskGorkStream {
    pub fn start(
        hwnd: HWND,
        endpoint: String,
        prompt: String,
        history: Vec<AskMessage>,
        generation: u64,
    ) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        let request = Arc::new(Mutex::new(None));
        let flag = cancel.clone();
        let request_slot = request.clone();
        let hwnd_bits = hwnd.0 as isize;
        let join = thread::spawn(move || {
            let hwnd = HWND(hwnd_bits as *mut _);
            match stream_prompt(
                &endpoint,
                &prompt,
                &history,
                &flag,
                &request_slot,
                hwnd,
                generation,
            ) {
                Ok(()) => unsafe {
                    let _ = PostMessageW(
                        hwnd,
                        WM_ASK_GORK_DONE,
                        WPARAM(generation as usize),
                        LPARAM(0),
                    );
                },
                Err(err) => {
                    if !flag.load(Ordering::SeqCst) {
                        let payload = Box::into_raw(Box::new(err));
                        unsafe {
                            let _ = PostMessageW(
                                hwnd,
                                WM_ASK_GORK_ERROR,
                                WPARAM(generation as usize),
                                LPARAM(payload as isize),
                            );
                        }
                    }
                }
            }
        });
        Self {
            cancel,
            request,
            join: Some(join),
        }
    }

    pub fn cancel(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        close_request_handle(&self.request);
        // Do not join the WinHTTP worker on the UI thread. Closing the request
        // handle unblocks the read; the worker exits on its own.
        let _ = self.join.take();
    }
}

impl Drop for AskGorkStream {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn close_request_handle(slot: &Mutex<Option<isize>>) {
    if let Ok(mut guard) = slot.lock() {
        if let Some(handle) = guard.take() {
            unsafe {
                let _ = WinHttpCloseHandle(handle as *mut _);
            }
        }
    }
}

fn stream_prompt(
    endpoint: &str,
    prompt: &str,
    history: &[AskMessage],
    cancel: &AtomicBool,
    request_slot: &Mutex<Option<isize>>,
    hwnd: HWND,
    generation: u64,
) -> Result<(), String> {
    let url = parse_url(endpoint)?;
    let body = build_body(prompt, history);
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
        let _ = WinHttpSetTimeouts(session, 5_000, 8_000, 15_000, 30_000);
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
            windows::core::PCWSTR::from_raw(wide("POST").as_ptr()),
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
        if let Ok(mut slot) = request_slot.lock() {
            *slot = Some(request as isize);
        }
        if cancel.load(Ordering::SeqCst) {
            close_request_handle(request_slot);
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Ok(());
        }
        let headers = wide("Content-Type: application/json\r\nAccept: text/event-stream\r\n");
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
            close_request_handle(request_slot);
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            if cancel.load(Ordering::SeqCst) {
                return Ok(());
            }
            return Err("Ask Gork request failed".into());
        }
        let mut status: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            windows::core::PCWSTR::null(),
            Some((&mut status as *mut u32).cast()),
            &mut size,
            std::ptr::null_mut(),
        );
        if !(200..300).contains(&status) {
            close_request_handle(request_slot);
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Err(format!("Ask Gork HTTP {status}"));
        }
        let mut parser = SseParser::default();
        let mut raw = Vec::new();
        let mut decoder = Utf8ChunkDecoder::default();
        let mut saw_sse = false;
        loop {
            if cancel.load(Ordering::SeqCst) {
                close_request_handle(request_slot);
                let _ = WinHttpCloseHandle(connect);
                let _ = WinHttpCloseHandle(session);
                return Ok(());
            }
            let mut buf = [0u8; 2048];
            let mut read = 0u32;
            if WinHttpReadData(
                request,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut read,
            )
            .is_err()
            {
                close_request_handle(request_slot);
                let _ = WinHttpCloseHandle(connect);
                let _ = WinHttpCloseHandle(session);
                if cancel.load(Ordering::SeqCst) {
                    return Ok(());
                }
                return Err("Ask Gork read failed".into());
            }
            if read == 0 {
                break;
            }
            raw.extend_from_slice(&buf[..read as usize]);
            let text = decoder.push(&buf[..read as usize]);
            if text.contains("data:") {
                saw_sse = true;
            }
            if saw_sse && !text.is_empty() {
                for delta in parser.push(&text) {
                    post_delta(hwnd, generation, delta);
                }
            }
        }
        if saw_sse {
            for delta in parser.finish() {
                post_delta(hwnd, generation, delta);
            }
        } else if let Ok(text) = String::from_utf8(raw) {
            post_delta(hwnd, generation, parse_non_streaming_response(&text));
        }
        close_request_handle(request_slot);
        let _ = WinHttpCloseHandle(connect);
        let _ = WinHttpCloseHandle(session);
        Ok(())
    }
}

fn post_delta(hwnd: HWND, generation: u64, delta: String) {
    let payload = Box::into_raw(Box::new(delta));
    unsafe {
        let _ = PostMessageW(
            hwnd,
            WM_ASK_GORK_DELTA,
            WPARAM(generation as usize),
            LPARAM(payload as isize),
        );
    }
}

fn build_body(prompt: &str, history: &[AskMessage]) -> String {
    let mut messages = Vec::new();
    for item in history {
        messages.push(format!(
            "{{\"role\":{},\"content\":{}}}",
            json_string(&item.role),
            json_string(&item.content)
        ));
    }
    messages.push(format!(
        "{{\"role\":\"user\",\"content\":{}}}",
        json_string(prompt)
    ));
    format!("{{\"stream\":true,\"messages\":[{}]}}", messages.join(","))
}

fn json_string(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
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
        return Err("Ask Gork endpoint must be http(s)".into());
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
