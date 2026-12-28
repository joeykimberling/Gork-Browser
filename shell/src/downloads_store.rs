use std::path::Path;

use gork_core_types::DownloadStore;

pub fn load(dir: &Path) -> DownloadStore {
    DownloadStore::load(dir)
}

pub fn save(dir: &Path, store: &DownloadStore) {
    let _ = store.save(dir);
}
