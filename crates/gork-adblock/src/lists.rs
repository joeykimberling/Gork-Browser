use std::io::Read;
use std::sync::OnceLock;

use flate2::read::GzDecoder;

/// Default public lists fetched only after an explicit Refresh click.
pub const DEFAULT_LIST_URLS: &[&str] = &[
    "https://easylist.to/easylist/easylist.txt",
    "https://easylist.to/easylist/easyprivacy.txt",
];

pub const FILTER_LIST_MAX_BYTES: usize = 8 * 1024 * 1024;

static EASYLIST: OnceLock<String> = OnceLock::new();
static EASYPRIVACY: OnceLock<String> = OnceLock::new();
static ANNOYANCES: OnceLock<String> = OnceLock::new();
static REMOVEPARAM: OnceLock<String> = OnceLock::new();

fn decode_gz(bytes: &[u8]) -> String {
    let mut decoder = GzDecoder::new(bytes);
    let mut out = String::new();
    decoder
        .read_to_string(&mut out)
        .expect("bundled starter list gzip");
    out
}

/// Bundled offline starter lists. Gzip keeps hostnames out of the shipped binary.
pub fn easylist_starter() -> &'static str {
    EASYLIST.get_or_init(|| decode_gz(include_bytes!("../lists/easylist-starter.txt.gz")))
}

pub fn easyprivacy_starter() -> &'static str {
    EASYPRIVACY.get_or_init(|| decode_gz(include_bytes!("../lists/easyprivacy-starter.txt.gz")))
}

pub fn annoyances_starter() -> &'static str {
    ANNOYANCES.get_or_init(|| decode_gz(include_bytes!("../lists/annoyances-starter.txt.gz")))
}

pub fn removeparam_starter() -> &'static str {
    REMOVEPARAM.get_or_init(|| decode_gz(include_bytes!("../lists/removeparam-starter.txt.gz")))
}

pub fn bundled_standard_lists() -> [&'static str; 3] {
    [
        easylist_starter(),
        easyprivacy_starter(),
        removeparam_starter(),
    ]
}

pub fn bundled_aggressive_lists() -> [&'static str; 4] {
    [
        easylist_starter(),
        easyprivacy_starter(),
        annoyances_starter(),
        removeparam_starter(),
    ]
}
