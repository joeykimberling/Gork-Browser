use gork_core_types::boosts::{
    boost_applies_to_frame, boost_applies_to_page, load_boosts, save_boosts, Boost, BoostStore,
};
use gork_core_types::feeds::{live_folder_refresh_allowed, parse_feed, FeedParseError};
use gork_core_types::import::{
    apply_imported_bookmarks, parse_chromium_bookmarks, parse_netscape_bookmarks,
    parse_password_csv, safe_import_path, ImportError,
};
use gork_core_types::live_folders::{load_live_folders, save_live_folders, LiveFolderStore};
use gork_core_types::shortcuts::{
    load_shortcuts, save_shortcuts, KeyChord, ShortcutCommand, ShortcutStore,
};
use gork_core_types::site_origin::normalized_site_origin;
use gork_core_types::windows::{promote_little_gork, CloseOutcome, WindowKind, WindowRegistry};
use gork_core_types::{load_bookmarks, save_bookmarks, BookmarkStore, PersistencePolicy};
use std::fs;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(name);
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::create_dir_all(&dir);
    dir
}

#[test]
fn boosts_are_origin_isolated_and_atomically_persisted() {
    let dir = temp_dir("gork-phase11a-boosts");
    let mut store = BoostStore::default();
    assert!(store.upsert(Boost {
        origin: "https://Example.COM/path".into(),
        enabled: true,
        css: "body{color:red}".into(),
        js: "window.pwned=1".into(),
        js_enabled: false,
    }));
    assert!(store.boost_for_page("https://example.com/hello").is_some());
    assert!(store.boost_for_page("https://evil-example.com").is_none());
    assert!(store
        .boost_for_page("https://example.com.evil.test")
        .is_none());
    assert!(store.boost_for_page("gork-ui://library").is_none());
    assert!(!boost_applies_to_page(
        "https://example.com",
        "https://other.test"
    ));
    assert!(!boost_applies_to_frame(
        "https://example.com",
        "https://cdn.example.net/frame"
    ));
    assert!(boost_applies_to_frame(
        "https://example.com",
        "https://example.com/frame"
    ));
    let boost = store.get("https://example.com").unwrap();
    assert!(!boost.js_enabled);
    save_boosts(&dir, &store).unwrap();
    assert!(dir.join("boosts.json").exists());
    assert!(!dir.join("boosts.json.tmp").exists());
    let loaded = load_boosts(&dir);
    assert_eq!(
        loaded.get("https://example.com").unwrap().css,
        "body{color:red}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn shortcuts_detect_conflicts_and_reset_defaults() {
    let mut store = ShortcutStore::defaults();
    assert!(store.conflicts().is_empty());
    assert_eq!(
        store.chord_for(ShortcutCommand::NewWindow).unwrap().label(),
        "Ctrl+N"
    );
    assert_eq!(
        store.chord_for(ShortcutCommand::Library).unwrap().label(),
        "Ctrl+Shift+O"
    );
    assert_eq!(
        store.chord_for(ShortcutCommand::History).unwrap().label(),
        "Ctrl+H"
    );
    assert_eq!(
        store.chord_for(ShortcutCommand::Feedback).unwrap().label(),
        "Ctrl+Shift+F"
    );
    let err = store
        .try_bind(
            ShortcutCommand::History,
            KeyChord::new(true, false, false, "N"),
        )
        .unwrap_err();
    assert_eq!(err, ShortcutCommand::NewWindow);
    store.reset_to_defaults();
    assert!(store.conflicts().is_empty());
    let dir = temp_dir("gork-phase11a-shortcuts");
    save_shortcuts(&dir, &store).unwrap();
    let loaded = load_shortcuts(&dir);
    assert_eq!(
        loaded
            .chord_for(ShortcutCommand::AskSelection)
            .unwrap()
            .label(),
        "Alt+G"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn netscape_and_chromium_bookmark_importers_keep_folders_and_reject_unsafe_urls() {
    let html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<DL>
<DT><H3>Work</H3>
<DL>
<DT><A HREF="https://example.com/a">Alpha &amp; Co</A>
<DT><A HREF="javascript:alert(1)">Bad</A>
<DT><A HREF="file:///tmp/x">File</A>
<DT><A HREF="data:text/html,hi">Data</A>
</DL>
</DL>"#;
    let items = parse_netscape_bookmarks(html).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Alpha & Co");
    assert_eq!(items[0].folder.as_deref(), Some("Work"));

    let json = r#"{
      "roots": {
        "bookmark_bar": {
          "type": "folder",
          "name": "Bookmarks bar",
          "children": [
            {"type":"url","name":"One","url":"https://one.test"},
            {"type":"folder","name":"Nested","children":[
              {"type":"url","name":"Two","url":"http://two.test"},
              {"type":"url","name":"Nope","url":"javascript:alert(1)"}
            ]}
          ]
        },
        "other": {"type":"folder","name":"Other","children":[]},
        "synced": {"type":"folder","name":"Synced","children":[]}
      }
    }"#;
    let chrome = parse_chromium_bookmarks(json).unwrap();
    assert_eq!(chrome.len(), 2);
    assert!(chrome.iter().any(|item| item.url == "https://one.test"));
    assert!(chrome
        .iter()
        .any(|item| item.folder.as_deref() == Some("Bookmarks bar/Nested")));

    let mut store = BookmarkStore::default();
    assert_eq!(apply_imported_bookmarks(&mut store, &items), 1);
    let dir = temp_dir("gork-phase11a-bookmarks");
    save_bookmarks(&dir, &store).unwrap();
    assert_eq!(load_bookmarks(&dir).items.len(), 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn password_csv_importers_handle_quotes_and_reject_unsafe_origins() {
    let chromium = "name,url,username,password\n\"Ex, Inc\",https://example.com,\"user,name\",\"p\"\"w\"\nBad,javascript:alert(1),a,b\n";
    let rows = parse_password_csv(chromium).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].username, "user,name");
    assert_eq!(rows[0].password, "p\"w");
    assert_eq!(rows[0].origin, "https://example.com");

    let firefox = "url,username,password,httpRealm,formActionOrigin\nhttps://ff.test,ada,secret,,https://ff.test\nhttps://ff.test,ada,secret2,,https://ff.test\n";
    let ff = parse_password_csv(firefox).unwrap();
    assert_eq!(ff.len(), 1);

    assert_eq!(parse_password_csv(""), Err(ImportError::Empty));
    assert!(safe_import_path("../secret.csv").is_err());
    assert!(safe_import_path("C:\\Users\\me\\passwords.csv").is_ok());
}

#[test]
fn netscape_parser_survives_malformed_html_and_utf8() {
    let unclosed = r#"<DL><DT><A HREF="https://example.com/a">Alpha"#;
    let parsed = parse_netscape_bookmarks(unclosed).expect("unclosed anchor must not panic");
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].url, "https://example.com/a");

    let malformed_folder = "<DL><DT><H3 </H3>>Broken<DL></DL>";
    let folders = parse_netscape_bookmarks(malformed_folder).expect("malformed h3 must not panic");
    assert!(folders.is_empty());

    let utf8 = "<DL><DT><A HREF=\"https://example.com/cafe\">café sans fermeture";
    let utf = parse_netscape_bookmarks(utf8).expect("utf-8 after missing </a> must not panic");
    assert_eq!(utf.len(), 1);
    assert_eq!(utf[0].title, "café sans fermeture");
}

#[test]
fn rss_and_atom_parser_keeps_http_links_and_rejects_unsafe_xml() {
    let rss = r#"<?xml version="1.0"?><rss version="2.0"><channel>
      <title>News</title>
      <item><title>Hello</title><link>https://news.test/a</link></item>
      <item><title>Bad</title><link>javascript:alert(1)</link></item>
    </channel></rss>"#;
    let parsed = parse_feed(rss).unwrap();
    assert_eq!(parsed.items.len(), 1);
    assert_eq!(parsed.items[0].url, "https://news.test/a");

    let atom = r#"<?xml version="1.0"?><feed xmlns="http://www.w3.org/2005/Atom">
      <title>Atom</title>
      <entry><title>Entry</title><link rel="alternate" href="http://atom.test/x"/></entry>
    </feed>"#;
    let atom_parsed = parse_feed(atom).unwrap();
    assert_eq!(atom_parsed.items[0].url, "http://atom.test/x");

    let xxe = r#"<?xml version="1.0"?><!DOCTYPE foo [<!ENTITY xxe SYSTEM "file:///etc/passwd">]><rss><channel></channel></rss>"#;
    assert_eq!(parse_feed(xxe), Err(FeedParseError::UnsafeXml));
    assert_eq!(
        parse_feed("<!ENTITY xxe SYSTEM \"file:///etc/passwd\"><rss></rss>"),
        Err(FeedParseError::UnsafeXml)
    );
    let prose = r#"<rss><channel><title>Public system notes</title>
      <item><title>The public transit system update</title><link>https://news.test/b</link></item>
    </channel></rss>"#;
    let prose_feed = parse_feed(prose).expect("ordinary RSS prose must parse");
    assert_eq!(prose_feed.items.len(), 1);
    assert_eq!(parse_feed("<not-a-feed>"), Err(FeedParseError::Unsupported));
    assert!(!live_folder_refresh_allowed(false));
    assert!(live_folder_refresh_allowed(true));
}

#[test]
fn live_folders_persist_and_apply_feed_on_explicit_refresh() {
    let dir = temp_dir("gork-phase11a-live");
    let mut store = LiveFolderStore::default();
    let id = store.add("News", "https://news.test/rss.xml").unwrap();
    assert!(store.add("Bad", "javascript:alert(1)").is_none());
    assert!(store.add("Plain", "http://news.test/rss.xml").is_none());
    store
        .apply_feed_xml(
            id,
            "<rss><channel><item><title>A</title><link>https://news.test/a</link></item></channel></rss>",
        )
        .unwrap();
    save_live_folders(&dir, &store).unwrap();
    let loaded = load_live_folders(&dir);
    assert_eq!(loaded.folders[0].items.len(), 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn multi_window_lifecycle_and_private_persistence_gating() {
    let mut registry = WindowRegistry::new();
    let main = registry.open(WindowKind::Main, false, "personal");
    let second = registry.open(WindowKind::Main, false, "work");
    let little = registry.open(WindowKind::LittleGork, true, "work");
    assert_eq!(registry.len(), 3);
    assert_eq!(registry.close(second), CloseOutcome::Continue);
    assert_eq!(registry.close(little), CloseOutcome::Continue);
    assert_eq!(registry.close(main), CloseOutcome::Quit);

    let promoted = promote_little_gork(&gork_core_types::WindowRecord {
        id: 9,
        kind: WindowKind::LittleGork,
        private_mode: true,
        container_id: "work".into(),
    });
    assert!(promoted.private_mode);
    assert_eq!(promoted.container_id, "work");
    assert_eq!(promoted.kind, WindowKind::Private);

    let private = PersistencePolicy::private();
    assert!(!private.may_write_history());
    assert!(!private.may_write_downloads());
    assert!(!private.may_write_session());
    assert!(!private.may_write_bookmarks());
    assert!(!private.may_write_boosts());
    assert!(!private.may_write_shortcuts());
    assert!(!private.may_write_live_folders());
    assert!(PersistencePolicy::normal().may_write_history());
}

#[test]
fn origin_normalization_never_uses_wildcards() {
    assert_eq!(
        normalized_site_origin("https://Example.COM:443/a").as_deref(),
        Some("https://example.com")
    );
    assert!(normalized_site_origin("https://*.example.com").is_none());
}
