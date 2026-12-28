fn main() {
    #[cfg(not(windows))]
    {
        eprintln!("gork-browser is a Windows-only application.");
        std::process::exit(2);
    }

    #[cfg(windows)]
    {
        harden_dll_search();
        if let Err(err) = app::run() {
            eprintln!("gork-browser failed: {err}");
            std::process::exit(1);
        }
    }
}

#[cfg(windows)]
fn harden_dll_search() {
    const LOAD_LIBRARY_SEARCH_APPLICATION_DIR: u32 = 0x0000_0200;
    const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;
    #[link(name = "kernel32")]
    extern "system" {
        fn SetDefaultDllDirectories(directory_flags: u32) -> i32;
    }
    unsafe {
        let _ = SetDefaultDllDirectories(
            LOAD_LIBRARY_SEARCH_APPLICATION_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
    }
}

#[cfg(windows)]
extern crate windows_core;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod ask_gork;
#[cfg(windows)]
mod ask_gork_http;
#[cfg(windows)]
mod autocomplete_ui;
#[cfg(windows)]
mod backend_ffi;
#[cfg(windows)]
mod chrome;
#[cfg(windows)]
mod command_palette_modal;
#[cfg(windows)]
mod compact_overlay;
#[cfg(windows)]
mod crash_handler;
#[cfg(windows)]
mod crash_ui;
#[cfg(windows)]
mod credentials;
#[cfg(windows)]
mod downloads_popup;
#[cfg(windows)]
mod downloads_store;
#[cfg(windows)]
mod feedback_ui;
#[cfg(windows)]
mod find_bar;
#[cfg(windows)]
mod glance;
#[cfg(windows)]
mod glass;
#[cfg(windows)]
mod http;
#[cfg(windows)]
mod icon;
#[cfg(windows)]
mod layout;
#[cfg(windows)]
mod library_ui;
#[cfg(windows)]
mod little_gork;
#[cfg(windows)]
mod live_folder_http;
#[cfg(windows)]
mod modal;
#[cfg(windows)]
mod omnibar_modal;
#[cfg(windows)]
mod optical_glass;
#[cfg(windows)]
mod passwords_ui;
#[cfg(windows)]
mod pill_button;
#[cfg(windows)]
mod pip_window;
#[cfg(windows)]
mod qa_adblock;
#[cfg(windows)]
mod save_login_ui;
#[cfg(windows)]
mod security_runtime;
#[cfg(windows)]
mod settings_ui;
#[cfg(windows)]
mod shield_ui;
#[cfg(windows)]
mod sidebar;
#[cfg(windows)]
mod theme;
#[cfg(windows)]
mod titlebar;
#[cfg(windows)]
mod toast;
#[cfg(windows)]
mod ui_assets;
#[cfg(windows)]
mod uia;
#[cfg(windows)]
mod winutil;
#[cfg(windows)]
mod workspace_rename;
