use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::matcher::DomainMatcher;
use crate::parser::parse_rules;

/// Public hosts list fetched only when the user clicks Refresh Adblock List.
pub const DEFAULT_LIST_URL: &str =
    "https://pgl.yoyo.org/adservers/serverlist.php?hostformat=hosts&showintro=0&mimetype=plaintext";

const BUNDLED_LIST: &str = include_str!("../data/default-domains.txt");

pub fn bundled_list() -> &'static str {
    BUNDLED_LIST
}

pub fn rules_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("adblock-rules.txt")
}

/// Load the local cache when present; otherwise use the bundled default list.
/// Never performs a network fetch.
pub fn load_rules(user_data_dir: &Path) -> DomainMatcher {
    if let Ok(text) = fs::read_to_string(rules_path(user_data_dir)) {
        let rules = parse_rules(&text);
        if !rules.is_empty() {
            return DomainMatcher::from_rules(&rules);
        }
    }
    DomainMatcher::bundled()
}

pub fn save_rules(user_data_dir: &Path, text: &str) -> io::Result<()> {
    fs::create_dir_all(user_data_dir)?;
    let rules = parse_rules(text);
    if rules.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "adblock list contained no usable domains",
        ));
    }
    let mut body = rules.join("\n");
    body.push('\n');
    fs::write(rules_path(user_data_dir), body)
}
