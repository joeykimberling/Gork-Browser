//! Shell-side security stores and MOTW writes. Zero network.

use std::fs;
use std::path::Path;

use gork_security::{
    format_zone_identifier, motw_should_apply, ClientCertSessionCache, HstsStore,
    HttpsFirstSession, PermissionStore,
};

pub struct SecurityRuntime {
    pub hsts: HstsStore,
    pub permissions: PermissionStore,
    pub https_session: HttpsFirstSession,
    pub cert_cache: ClientCertSessionCache,
}

impl SecurityRuntime {
    pub fn load(user_data_dir: &Path, private_window: bool) -> Self {
        Self {
            hsts: if private_window {
                HstsStore::with_preload()
            } else {
                HstsStore::load(user_data_dir)
            },
            permissions: PermissionStore::load(user_data_dir, private_window),
            https_session: HttpsFirstSession::default(),
            cert_cache: ClientCertSessionCache::default(),
        }
    }

    pub fn persist(&self, user_data_dir: &Path, private_window: bool) {
        let _ = self.hsts.save(user_data_dir, private_window);
        let _ = self.permissions.save(user_data_dir, private_window);
    }
}

pub fn write_motw(path: &str, download_url: &str, referrer: &str, private_window: bool) {
    if path.is_empty() || !motw_should_apply(download_url) {
        return;
    }
    let Some(body) = format_zone_identifier(download_url, referrer, private_window) else {
        return;
    };
    let ads = format!("{path}:Zone.Identifier");
    let _ = fs::write(ads, body);
}

pub fn write_interstitial(user_data_dir: &Path, name: &str, html: &str) -> String {
    let dir = user_data_dir.join("ui");
    let _ = fs::create_dir_all(&dir);
    let path = dir.join(name);
    let _ = fs::write(&path, html);
    crate::ui_assets::file_url(&path)
}
