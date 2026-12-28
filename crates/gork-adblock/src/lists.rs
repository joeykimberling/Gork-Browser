/// Bundled offline starter lists. Never fetched at startup or idle.
pub const EASYLIST_STARTER: &str = include_str!("../lists/easylist-starter.txt");
pub const EASYPRIVACY_STARTER: &str = include_str!("../lists/easyprivacy-starter.txt");
pub const ANNOYANCES_STARTER: &str = include_str!("../lists/annoyances-starter.txt");
pub const REMOVEPARAM_STARTER: &str = include_str!("../lists/removeparam-starter.txt");

/// Default public lists fetched only after an explicit Refresh click.
pub const DEFAULT_LIST_URLS: &[&str] = &[
    "https://easylist.to/easylist/easylist.txt",
    "https://easylist.to/easylist/easyprivacy.txt",
];

pub const FILTER_LIST_MAX_BYTES: usize = 8 * 1024 * 1024;

pub fn bundled_standard_lists() -> [&'static str; 3] {
    [EASYLIST_STARTER, EASYPRIVACY_STARTER, REMOVEPARAM_STARTER]
}

pub fn bundled_aggressive_lists() -> [&'static str; 4] {
    [
        EASYLIST_STARTER,
        EASYPRIVACY_STARTER,
        ANNOYANCES_STARTER,
        REMOVEPARAM_STARTER,
    ]
}
