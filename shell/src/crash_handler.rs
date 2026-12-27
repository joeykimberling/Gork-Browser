use std::path::PathBuf;
use std::sync::Mutex;

use windows::Win32::System::Diagnostics::Debug::{
    SetUnhandledExceptionFilter, EXCEPTION_EXECUTE_HANDLER, EXCEPTION_POINTERS,
};

static DUMP_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static QA_MODE: Mutex<bool> = Mutex::new(false);

pub fn install(dump_dir: PathBuf, qa_mode: bool) {
    if let Ok(mut slot) = DUMP_DIR.lock() {
        *slot = Some(dump_dir);
    }
    if let Ok(mut slot) = QA_MODE.lock() {
        *slot = qa_mode;
    }
    unsafe {
        SetUnhandledExceptionFilter(Some(filter));
    }
}

pub fn write_dump_now() {
    let dir = DUMP_DIR
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_else(|| PathBuf::from("."));
    let qa = QA_MODE.lock().ok().map(|g| *g).unwrap_or(false);
    let _ = std::fs::create_dir_all(&dir);
    #[cfg(windows)]
    {
        // Local MiniDumpWriteDump; never uploaded from this handler.
        let dump_path = dir.join("gork-crash.dmp");
        unsafe {
            use windows::Win32::Foundation::{CloseHandle, GENERIC_WRITE};
            use windows::Win32::Storage::FileSystem::{
                CreateFileW, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_MODE,
            };
            use windows::Win32::System::Diagnostics::Debug::{
                MiniDumpWithDataSegs, MiniDumpWriteDump,
            };
            use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId};

            let wide: Vec<u16> = dump_path
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            if let Ok(file) = CreateFileW(
                windows::core::PCWSTR(wide.as_ptr()),
                GENERIC_WRITE.0,
                FILE_SHARE_MODE(0),
                None,
                CREATE_ALWAYS,
                FILE_ATTRIBUTE_NORMAL,
                None,
            ) {
                let _ = MiniDumpWriteDump(
                    GetCurrentProcess(),
                    GetCurrentProcessId(),
                    file,
                    MiniDumpWithDataSegs,
                    None,
                    None,
                    None,
                );
                let _ = CloseHandle(file);
            }
        }
    }
    let _ = qa;
}

pub fn trigger_qa_crash() {
    write_dump_now();
    std::process::abort();
}

unsafe extern "system" fn filter(_info: *const EXCEPTION_POINTERS) -> i32 {
    write_dump_now();
    EXCEPTION_EXECUTE_HANDLER
}
