use std::path::PathBuf;

use gork_backend::{BackendConfig, BackendLibrary};

fn backend_library_path() -> Option<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../backend/build/bin");
    let candidates = [
        root.join("libgork_backend.so"),
        root.join("gork_backend.dll"),
        root.join("libgork_backend.dll"),
    ];
    candidates.into_iter().find(|path| path.exists())
}

fn clobber_stack() {
    let mut scratch = [0u8; 16 * 1024];
    for (index, byte) in scratch.iter_mut().enumerate() {
        *byte = (index % 251) as u8;
    }
    std::hint::black_box(&scratch);
}

#[test]
fn backend_calls_survive_library_move_and_stack_reuse() {
    let Some(path) = backend_library_path() else {
        eprintln!("skipping: native gork_backend library is not built");
        return;
    };
    let library = BackendLibrary::load(&path).expect("load backend library");
    let backend = library
        .create(&BackendConfig {
            user_data_dir: None,
            crash_dump_dir: None,
            qa_mode: true,
            initial_url: Some("about:blank".into()),
        })
        .expect("create backend");

    // The shell used to move BackendLibrary after create(). That relocated the
    // API table while Backend still pointed at the old address.
    let moved = library;
    clobber_stack();
    backend.tick_idle(1);
    let _ = backend.adblock_enabled();
    drop(backend);
    drop(moved);
}
