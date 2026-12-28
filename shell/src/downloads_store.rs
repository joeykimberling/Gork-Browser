use std::path::Path;

use gork_core_types::{DownloadRecord, DownloadStore};

pub fn load(dir: &Path) -> DownloadStore {
    DownloadStore::load(dir)
}

pub fn save(dir: &Path, store: &DownloadStore) {
    let _ = store.save(dir);
}

pub fn upsert_and_save(dir: &Path, store: &mut DownloadStore, record: DownloadRecord) {
    store.upsert(record);
    save(dir, store);
}
