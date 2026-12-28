use std::path::PathBuf;
use std::sync::Mutex;

use gork_core_types::{utc_iso8601_now, write_crash_metadata, CrashMetadata};
use windows::Win32::System::Diagnostics::Debug::{
    SetUnhandledExceptionFilter, EXCEPTION_EXECUTE_HANDLER, EXCEPTION_POINTERS,
};

static DUMP_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static USER_DATA_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static QA_MODE: Mutex<bool> = Mutex::new(false);
static PRIVATE_WINDOW: Mutex<bool> = Mutex::new(false);

pub fn install(dump_dir: PathBuf, user_data_dir: PathBuf, qa_mode: bool, private_window: bool) {
    if let Ok(mut slot) = DUMP_DIR.lock() {
        *slot = Some(dump_dir);
    }
    if let Ok(mut slot) = USER_DATA_DIR.lock() {
        *slot = Some(user_data_dir);
    }
    if let Ok(mut slot) = QA_MODE.lock() {
        *slot = qa_mode;
    }
    if let Ok(mut slot) = PRIVATE_WINDOW.lock() {
        *slot = private_window;
    }
    unsafe {
        SetUnhandledExceptionFilter(Some(filter));
    }
}

pub fn write_dump_now(module: &str, stack: &str) {
    let dir = DUMP_DIR
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_else(|| PathBuf::from("."));
    let user_dir = USER_DATA_DIR
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_else(|| PathBuf::from("."));
    let _ = std::fs::create_dir_all(&dir);
    let private_window = PRIVATE_WINDOW.lock().ok().map(|g| *g).unwrap_or(false);
    if !private_window {
        write_crash_metadata(
            &user_dir,
            &CrashMetadata {
                timestamp: utc_iso8601_now(),
                faulting_module: module.to_string(),
                stack_summary: stack.to_string(),
            },
        );
        let _ = std::fs::write(user_dir.join("session.crash"), b"crashed");
    }
    #[cfg(windows)]
    {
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
}

pub fn trigger_qa_crash(kind: &str) {
    write_dump_now("gork-browser.exe", kind);
    std::process::abort();
}

fn module_from_exception(info: *const EXCEPTION_POINTERS) -> String {
    unsafe {
        if info.is_null() {
            return "gork-browser.exe".into();
        }
        let record = (*info).ExceptionRecord;
        if record.is_null() {
            return "gork-browser.exe".into();
        }
        let address = (*record).ExceptionAddress;
        let mut module = windows::Win32::Foundation::HMODULE::default();
        let ok = windows::Win32::System::LibraryLoader::GetModuleHandleExW(
            windows::Win32::System::LibraryLoader::GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                | windows::Win32::System::LibraryLoader::GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            windows::core::PCWSTR(address as *const u16),
            &mut module,
        );
        if ok.is_err() {
            return "gork-browser.exe".into();
        }
        let mut buf = [0u16; 260];
        let len = windows::Win32::System::LibraryLoader::GetModuleFileNameW(module, &mut buf);
        if len == 0 {
            return "gork-browser.exe".into();
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        std::path::Path::new(&path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("gork-browser.exe")
            .to_string()
    }
}

unsafe extern "system" fn filter(info: *const EXCEPTION_POINTERS) -> i32 {
    let module = module_from_exception(info);
    write_dump_now(&module, "unhandled exception");
    EXCEPTION_EXECUTE_HANDLER
}
