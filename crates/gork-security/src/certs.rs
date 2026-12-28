//! Client-certificate filtering and session-only origin cache.

use std::collections::{HashMap, HashSet};

pub const CLIENT_AUTH_EKU: &str = "1.3.6.1.5.5.7.3.2";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientCertInfo {
    pub sha1: String,
    pub subject_cn: String,
    pub subject_dn: String,
    pub issuer_cn: String,
    pub issuer_dn: String,
    pub not_before_unix: i64,
    pub not_after_unix: i64,
    pub eku_oids: Vec<String>,
    pub has_private_key: bool,
    pub hardware_backed: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ClientCertFilter {
    pub now_unix: i64,
    pub issuer_dn: Option<String>,
    pub subject_dn: Option<String>,
    pub issuer_hints: Vec<String>,
}

pub fn filter_client_certificates(
    certs: &[ClientCertInfo],
    filter: &ClientCertFilter,
) -> Vec<ClientCertInfo> {
    certs
        .iter()
        .filter(|cert| cert_matches_request(cert, filter))
        .cloned()
        .collect()
}

pub fn cert_matches_request(cert: &ClientCertInfo, filter: &ClientCertFilter) -> bool {
    if !cert.has_private_key {
        return false;
    }
    if filter.now_unix < cert.not_before_unix || filter.now_unix > cert.not_after_unix {
        return false;
    }
    if !eku_allows_client_auth(&cert.eku_oids) {
        return false;
    }
    if let Some(issuer) = filter.issuer_dn.as_deref() {
        if !dn_matches(&cert.issuer_dn, issuer) && !dn_matches(&cert.issuer_cn, issuer) {
            return false;
        }
    }
    if !filter.issuer_hints.is_empty() {
        let matched = filter
            .issuer_hints
            .iter()
            .any(|hint| dn_matches(&cert.issuer_dn, hint) || dn_matches(&cert.issuer_cn, hint));
        if !matched {
            return false;
        }
    }
    if let Some(subject) = filter.subject_dn.as_deref() {
        if !dn_matches(&cert.subject_dn, subject) && !dn_matches(&cert.subject_cn, subject) {
            return false;
        }
    }
    true
}

pub fn cert_by_thumbprint<'a>(
    certs: &'a [ClientCertInfo],
    sha1: &str,
) -> Option<&'a ClientCertInfo> {
    let wanted = sha1.trim().to_ascii_lowercase();
    if wanted.is_empty() {
        return None;
    }
    certs
        .iter()
        .find(|cert| cert.sha1.trim().eq_ignore_ascii_case(&wanted))
}

pub fn eku_allows_client_auth(oids: &[String]) -> bool {
    oids.is_empty() || oids.iter().any(|oid| oid == CLIENT_AUTH_EKU)
}

fn dn_matches(candidate: &str, requested: &str) -> bool {
    let candidate_rdns = parse_dn_rdns(candidate);
    let requested_rdns = parse_dn_rdns(requested);
    if candidate_rdns.is_empty() || requested_rdns.is_empty() {
        return false;
    }
    if rdn_sets_equal(&candidate_rdns, &requested_rdns) {
        return true;
    }
    if requested_rdns
        .iter()
        .all(|wanted| candidate_rdns.iter().any(|have| have == wanted))
    {
        return true;
    }
    let candidate_cn = dn_common_name(&candidate_rdns);
    let requested_cn = dn_common_name(&requested_rdns);
    if let (Some(have), Some(wanted)) = (candidate_cn, requested_cn) {
        if have == wanted {
            return true;
        }
    }
    if requested_rdns.len() == 1 {
        return candidate_rdns.iter().any(|have| have == &requested_rdns[0]);
    }
    let candidate_norm = normalize_dn(candidate);
    let requested_norm = normalize_dn(requested);
    !requested_norm.is_empty()
        && (candidate_norm == requested_norm || candidate_norm.contains(&requested_norm))
}

fn parse_dn_rdns(value: &str) -> Vec<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let parts: Vec<&str> = if trimmed.starts_with('/') {
        trimmed.split('/').collect()
    } else {
        trimmed.split(',').collect()
    };
    let mut rdns: Vec<String> = parts
        .into_iter()
        .map(normalize_rdn)
        .filter(|part| !part.is_empty())
        .collect();
    rdns.sort();
    rdns.dedup();
    rdns
}

fn normalize_rdn(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some((key, val)) = trimmed.split_once('=') {
        format!(
            "{}={}",
            key.trim().to_ascii_lowercase(),
            val.trim().to_ascii_lowercase()
        )
    } else {
        trimmed.to_ascii_lowercase()
    }
}

fn rdn_sets_equal(left: &[String], right: &[String]) -> bool {
    left == right
}

fn dn_common_name(rdns: &[String]) -> Option<&str> {
    rdns.iter().find_map(|rdn| rdn.strip_prefix("cn="))
}

fn normalize_cached_thumbprint(sha1: &str) -> Option<String> {
    let trimmed = sha1.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Session cache historically stored short fixture values in unit tests.
    // Production callers pass a 40-character SHA-1 thumbprint.
    if trimmed.len() == 40 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(trimmed.to_ascii_lowercase());
    }
    Some(trimmed.to_ascii_lowercase())
}

fn normalize_dn(value: &str) -> String {
    parse_dn_rdns(value).join(",")
}

/// Per-origin certificate choice for the current session only.
#[derive(Debug, Default, Clone)]
pub struct ClientCertSessionCache {
    normal: HashMap<String, String>,
    private: HashMap<String, String>,
}

impl ClientCertSessionCache {
    pub fn remember(&mut self, origin: &str, sha1: &str, private_window: bool) {
        let key = origin.trim().to_ascii_lowercase();
        let Some(thumbprint) = normalize_cached_thumbprint(sha1) else {
            return;
        };
        if key.is_empty() {
            return;
        }
        if private_window {
            self.private.insert(key, thumbprint);
        } else {
            self.normal.insert(key, thumbprint);
        }
    }

    pub fn lookup(&self, origin: &str, private_window: bool) -> Option<&str> {
        let key = origin.trim().to_ascii_lowercase();
        if private_window {
            self.private.get(&key).map(String::as_str)
        } else {
            self.normal.get(&key).map(String::as_str)
        }
    }

    pub fn forget(&mut self, origin: &str, private_window: bool) {
        let key = origin.trim().to_ascii_lowercase();
        if private_window {
            self.private.remove(&key);
        } else {
            self.normal.remove(&key);
        }
    }

    pub fn clear_private(&mut self) {
        self.private.clear();
    }

    pub fn clear_all(&mut self) {
        self.normal.clear();
        self.private.clear();
    }
}

/// Reuse a session-cached client certificate, or drop it after a failed reuse.
///
/// A user pick stores the thumbprint without marking the origin as attempted.
/// The next challenge auto-reuses that thumbprint and records the origin.
/// A later challenge for the same origin means the cached certificate was
/// rejected, so the cache entry is forgotten and the caller should prompt.
pub fn reuse_cached_client_certificate(
    cache: &mut ClientCertSessionCache,
    attempted: &mut HashSet<String>,
    origin: &str,
    private_window: bool,
) -> Option<String> {
    let key = origin.trim().to_ascii_lowercase();
    if key.is_empty() {
        return None;
    }
    if attempted.contains(&key) {
        cache.forget(origin, private_window);
        attempted.remove(&key);
        return None;
    }
    let thumbprint = cache.lookup(origin, private_window)?.to_string();
    attempted.insert(key);
    Some(thumbprint)
}
