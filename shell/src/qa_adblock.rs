use std::ffi::c_void;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use gork_adblock::{
    evaluate_off_phase, evaluate_standard_phase, qa_fixture_html, qa_probe_script, AdblockRuntime,
    QaAdblockReport, QaProbe, ShieldMode, QA_FETCH_PATH, QA_IMAGE_PATH, QA_PAGE_PATH,
    QA_SCRIPT_PATH,
};
use gork_backend::{default_backend_candidates, BackendConfig, BackendLibrary};
use windows::core::w;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, PeekMessageW, TranslateMessage, MSG,
    PM_REMOVE, WS_OVERLAPPEDWINDOW,
};

struct FixtureServer {
    addr: String,
    paths: Arc<Mutex<Vec<String>>>,
}

impl FixtureServer {
    fn start() -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?.to_string();
        let paths = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&paths);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = serve(stream, &log);
            }
        });
        Ok(Self { addr, paths })
    }

    fn snapshot(&self) -> Vec<String> {
        self.paths.lock().map(|g| g.clone()).unwrap_or_default()
    }

    fn clear(&self) {
        if let Ok(mut paths) = self.paths.lock() {
            paths.clear();
        }
    }
}

fn serve(mut stream: TcpStream, log: &Arc<Mutex<Vec<String>>>) -> std::io::Result<()> {
    let mut buf = [0u8; 2048];
    let n = stream.read(&mut buf)?;
    let req = String::from_utf8_lossy(&buf[..n]);
    let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
    if let Ok(mut paths) = log.lock() {
        paths.push(path.clone());
    }
    let (status, body, mime) = match path.as_str() {
        QA_PAGE_PATH => ("200 OK", qa_fixture_html(), "text/html; charset=utf-8"),
        QA_SCRIPT_PATH => (
            "200 OK",
            "window.__gorkQaAdScript=true;",
            "application/javascript",
        ),
        QA_IMAGE_PATH => ("200 OK", "GIF89a", "image/gif"),
        QA_FETCH_PATH => ("200 OK", "tracked", "text/plain"),
        _ => ("404 Not Found", "missing", "text/plain"),
    };
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes())
}

fn pump() {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn wait_until(timeout: Duration, mut ready: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        pump();
        if ready() {
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    false
}

unsafe extern "C" fn on_js(user: *mut c_void, _view: *mut c_void, text: *const std::ffi::c_char) {
    if user.is_null() || text.is_null() {
        return;
    }
    let slot = &*(user as *const Mutex<Option<String>>);
    if let Ok(cstr) = std::ffi::CStr::from_ptr(text).to_str() {
        if let Ok(mut guard) = slot.lock() {
            *guard = Some(cstr.to_string());
        }
    }
}

fn parse_probe(raw: &str) -> Option<QaProbe> {
    let trimmed = raw.trim().trim_matches('"').replace("\\\"", "\"");
    serde_json::from_str(raw)
        .ok()
        .or_else(|| serde_json::from_str(&trimmed).ok())
}

fn write_report(path: &Path, report: &QaAdblockReport) -> i32 {
    let json =
        serde_json::to_string_pretty(report).unwrap_or_else(|_| "{\"passed\":false}".to_string());
    if std::fs::write(path, json).is_err() {
        return 2;
    }
    if report.passed {
        0
    } else {
        1
    }
}

fn failed_report() -> QaAdblockReport {
    let empty = gork_adblock::QaPhaseReport {
        mode: "Standard".into(),
        script_blocked: false,
        image_blocked: false,
        fetch_blocked: false,
        cosmetic_hidden: false,
        script_loaded: false,
        image_loaded: false,
        fetch_loaded: false,
        cosmetic_visible: false,
        blocked_count: 0,
        server_paths: Vec::new(),
        passed: false,
    };
    let mut off = empty.clone();
    off.mode = "Off".into();
    QaAdblockReport {
        passed: false,
        standard: empty,
        off,
    }
}

pub fn run(report_path: &Path, user_data_dir: &Path) -> i32 {
    let _ = std::fs::create_dir_all(user_data_dir);
    match run_inner(report_path, user_data_dir) {
        Ok(code) => code,
        Err(_) => write_report(report_path, &failed_report()),
    }
}

fn run_inner(report_path: &Path, user_data_dir: &Path) -> Result<i32, String> {
    let server = FixtureServer::start().map_err(|err| err.to_string())?;
    let page = format!("http://{}{QA_PAGE_PATH}", server.addr);
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| Path::new(".").to_path_buf());
    let lib = BackendLibrary::load_from_candidates(&default_backend_candidates(&exe_dir))
        .map_err(|err| err.to_string())?;
    let backend = lib
        .create(&BackendConfig {
            user_data_dir: Some(user_data_dir.to_path_buf()),
            crash_dump_dir: None,
            qa_mode: true,
            initial_url: Some(page.clone()),
        })
        .map_err(|err| err.to_string())?;

    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("gork-qa-adblock"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            800,
            600,
            None,
            None,
            None,
            None,
        )
        .map_err(|err| err.to_string())?
    };

    let mut runtime = AdblockRuntime::load(user_data_dir, true);
    runtime.profile_mut().global_mode = ShieldMode::Standard;
    runtime.rebuild();
    backend.set_adblock_enabled(true);
    backend.set_adblock_shield_mode(ShieldMode::Standard.as_ffi());
    let json = runtime
        .content_blocker_json(ShieldMode::Standard)
        .map_err(|err| err.to_string())?;
    let _ = backend.set_content_blocker_json(&json);

    let view = unsafe {
        backend
            .create_view(hwnd.0 as *mut _, "about:blank", None)
            .map_err(|err| err.to_string())?
    };
    let css = runtime.cosmetic_css(&page);
    let script = runtime.cosmetic_script(&page);
    let _ = backend.set_view_adblock(view, ShieldMode::Standard.as_ffi(), &css, &script);
    backend.reset_view_adblock_stats(view);
    let _ = backend.load_url(view, &page);
    let _ = wait_until(Duration::from_secs(20), || !backend.view_is_loading(view));
    thread::sleep(Duration::from_millis(750));
    pump();

    let standard_probe = eval_probe(&backend, view)?;
    let standard = evaluate_standard_phase(
        &standard_probe,
        backend.view_blocked_count(view),
        &server.snapshot(),
    );

    runtime
        .profile_mut()
        .set_site_override("127.0.0.1", Some(ShieldMode::Off));
    runtime.rebuild();
    backend.set_adblock_shield_mode(ShieldMode::Off.as_ffi());
    let _ = backend.set_content_blocker_json("[]");
    let _ = backend.set_view_adblock(view, ShieldMode::Off.as_ffi(), "", "");
    server.clear();
    backend.reset_view_adblock_stats(view);
    let _ = backend.load_url(view, &page);
    let _ = wait_until(Duration::from_secs(20), || !backend.view_is_loading(view));
    thread::sleep(Duration::from_millis(750));
    pump();
    let off_probe = eval_probe(&backend, view)?;
    let off = evaluate_off_phase(
        &off_probe,
        backend.view_blocked_count(view),
        &server.snapshot(),
    );

    backend.destroy_view(view);
    unsafe {
        let _ = DestroyWindow(hwnd);
    }

    let report = QaAdblockReport {
        passed: standard.passed && off.passed,
        standard,
        off,
    };
    Ok(write_report(report_path, &report))
}

fn eval_probe(
    backend: &gork_backend::Backend,
    view: gork_backend::ViewHandle,
) -> Result<QaProbe, String> {
    let slot: Mutex<Option<String>> = Mutex::new(None);
    let ok = unsafe {
        backend.evaluate_javascript_async(
            view,
            qa_probe_script(),
            Some(on_js),
            &slot as *const _ as *mut _,
        )
    };
    if !ok {
        return Err("evaluate_javascript_async unavailable".into());
    }
    let ready = wait_until(Duration::from_secs(8), || {
        slot.lock().ok().and_then(|guard| guard.clone()).is_some()
    });
    if !ready {
        return Err("javascript probe timed out".into());
    }
    let raw = slot
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
        .unwrap_or_default();
    parse_probe(&raw).ok_or_else(|| format!("javascript probe was not JSON: {raw}"))
}
