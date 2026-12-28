//! Shell-side security stores and MOTW writes. Zero network.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use gork_security::{
    format_zone_identifier, motw_should_apply, ClientCertInfo, ClientCertSessionCache, HstsStore,
    HttpsFirstSession, PermissionKind, PermissionStore,
};

#[derive(Debug, Clone)]
pub enum PendingSecurityUi {
    None,
    Interstitial {
        allow_http: bool,
        http_url: String,
    },
    Certs {
        origin: String,
        certs: Vec<ClientCertInfo>,
        request_id: u64,
        mtls_available: bool,
    },
    Permission {
        origin: String,
        kind: PermissionKind,
        request_id: u64,
    },
}

pub struct SecurityRuntime {
    pub hsts: HstsStore,
    pub permissions: PermissionStore,
    pub https_session: HttpsFirstSession,
    pub cert_cache: ClientCertSessionCache,
    pub cert_cache_attempted: HashSet<String>,
    pub pending: PendingSecurityUi,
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
            cert_cache_attempted: HashSet::new(),
            pending: PendingSecurityUi::None,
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
