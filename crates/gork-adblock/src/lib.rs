//! Host and domain matcher for the built-in adblocker.
//!
//! Startup loads a local cache or the bundled default list. Network refresh is
//! the caller's responsibility and must happen only after an explicit user click.

mod http_status;
mod matcher;
mod parser;
mod store;

pub use http_status::refresh_status_ok;
pub use matcher::{extract_host, normalize_host, DomainMatcher};
pub use parser::parse_rules;
pub use store::{bundled_list, load_rules, rules_path, save_rules, DEFAULT_LIST_URL};
