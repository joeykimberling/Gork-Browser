use std::path::PathBuf;

use gork_backend::{default_backend_candidates, BackendError, BackendLibrary};

#[test]
fn missing_dll_is_a_clean_error() {
    let err = match BackendLibrary::load_from_candidates(&[PathBuf::from(
        "/definitely/missing/gork_backend.dll",
    )]) {
        Ok(_) => panic!("expected missing backend library"),
        Err(err) => err,
    };
    assert!(matches!(err, BackendError::NotFound(_)));
}

#[test]
fn default_candidates_include_exe_dir() {
    let candidates = default_backend_candidates(PathBuf::from("/opt/gork").as_path());
    assert!(candidates[0].starts_with("/opt/gork"));
}
