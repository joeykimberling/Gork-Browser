use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use gork_adblock::{
    compile_content_blocker_json, rewrite_navigation_url, strip_tracking_params,
    unwrap_bounce_tracker, validate_content_blocker_json, validate_list_bytes, validate_list_url,
    AdblockProfile, AdblockRuntime, CustomList, ShieldMode,
};

fn temp_dir(prefix: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "{prefix}-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn bundled_engine_blocks_ads_trackers_and_fixture_paths() {
    let runtime = AdblockRuntime::bundled();
    assert!(
        runtime
            .check_network(
                "https://ads.doubleclick.net/pagead/pixel",
                "https://news.example/",
                "image"
            )
            .blocked
    );
    assert!(
        runtime
            .check_network(
                "https://www.google-analytics.invalid/collect",
                "https://news.example/",
                "xmlhttprequest"
            )
            .blocked
    );
    assert!(
        runtime
            .check_network(
                "http://127.0.0.1:9/ad-banner.js",
                "http://127.0.0.1:9/fixture.html",
                "script"
            )
            .blocked
    );
    assert!(
        runtime
            .check_network(
                "http://127.0.0.1:9/pixel.gif",
                "http://127.0.0.1:9/fixture.html",
                "image"
            )
            .blocked
    );
    assert!(
        runtime
            .check_network(
                "http://127.0.0.1:9/tracker",
                "http://127.0.0.1:9/fixture.html",
                "xmlhttprequest"
            )
            .blocked
    );
    assert!(
        !runtime
            .check_network(
                "https://kagi.com/search?q=gork",
                "https://kagi.com/",
                "document"
            )
            .blocked
    );
}

#[test]
fn allowlist_exception_overrides_block() {
    let profile = AdblockProfile {
        custom_rules: "||ads.example^\n@@||ads.example^\n".into(),
        ..AdblockProfile::default()
    };
    let mut runtime = AdblockRuntime::bundled();
    runtime.profile_mut().custom_rules = profile.custom_rules.clone();
    runtime.rebuild();
    assert!(
        !runtime
            .check_network(
                "https://ads.example/banner",
                "https://news.example/",
                "script"
            )
            .blocked
    );
}

#[test]
fn cosmetic_css_hides_ad_banner_and_is_origin_scoped() {
    let runtime = AdblockRuntime::bundled();
    let css = runtime.cosmetic_css("https://news.example/story");
    assert!(css.contains(".ad-banner"), "css={css}");
    assert!(css.contains("display:none!important"));
    let script = runtime.cosmetic_script("https://news.example/story");
    assert!(script.contains("news.example"));
    assert!(script.contains("gork-shield-css"));
    assert!(!script.contains("</script>"));
}

#[test]
fn removeparam_and_bounce_unwrap_preserve_other_query_keys() {
    let stripped = strip_tracking_params(
        "https://shop.example/item?id=42&utm_source=news&fbclid=abc&keep=1&gclid=zzz",
    );
    assert_eq!(stripped, "https://shop.example/item?id=42&keep=1");
    let bounced = unwrap_bounce_tracker(
        "https://l.facebook.com/l.php?u=https%3A%2F%2Fshop.example%2Fitem%3Fid%3D42",
    );
    assert_eq!(bounced, "https://shop.example/item?id=42");
    let rewritten =
        rewrite_navigation_url("https://shop.example/item?utm_medium=social&id=7&mc_eid=abc");
    assert_eq!(rewritten, "https://shop.example/item?id=7");
}

#[test]
fn shield_off_skips_blocking_cosmetics_and_param_strip() {
    let mut runtime = AdblockRuntime::bundled();
    runtime.profile_mut().global_mode = ShieldMode::Off;
    runtime.rebuild();
    assert!(
        !runtime
            .check_network(
                "https://ads.doubleclick.net/pagead",
                "https://news.example/",
                "script"
            )
            .blocked
    );
    assert!(runtime.cosmetic_css("https://news.example/").is_empty());
    assert_eq!(
        runtime.rewrite_main_frame("https://shop.example/?utm_source=x&id=1"),
        "https://shop.example/?utm_source=x&id=1"
    );
}

#[test]
fn per_site_override_beats_global_standard() {
    let mut runtime = AdblockRuntime::bundled();
    runtime
        .profile_mut()
        .set_site_override("news.example", Some(ShieldMode::Off));
    assert_eq!(
        runtime.effective_mode("https://news.example/story"),
        ShieldMode::Off
    );
    assert!(
        !runtime
            .check_network(
                "https://ads.doubleclick.net/x",
                "https://news.example/story",
                "script"
            )
            .blocked
    );
    runtime
        .profile_mut()
        .set_site_override("news.example", Some(ShieldMode::Aggressive));
    runtime.rebuild();
    assert_eq!(
        runtime.effective_mode("https://www.news.example/"),
        ShieldMode::Aggressive
    );
    let css = runtime.cosmetic_css("https://news.example/");
    assert!(css.contains("cookie-banner") || css.contains(".ad-banner"));
}

#[test]
fn custom_rules_and_https_list_validation() {
    assert!(validate_list_url("https://easylist.to/easylist/easylist.txt").is_ok());
    assert!(validate_list_url("http://easylist.to/easylist/easylist.txt").is_err());
    assert!(validate_list_url("file:///tmp/list.txt").is_err());
    assert!(validate_list_bytes(0).is_err());
    assert!(validate_list_bytes(8 * 1024 * 1024 + 1).is_err());
    assert!(validate_list_bytes(128).is_ok());

    let mut runtime = AdblockRuntime::bundled();
    runtime.profile_mut().custom_rules =
        "||custom-ads.test^\n@@||allowed.custom-ads.test^\nexample.com##.ad-banner\n".into();
    runtime.rebuild();
    assert!(
        runtime
            .check_network(
                "https://cdn.custom-ads.test/x",
                "https://example.com/",
                "script"
            )
            .blocked
    );
}

#[test]
fn content_blocker_json_is_valid_and_respects_off_mode() {
    let profile = AdblockProfile::default();
    let json = compile_content_blocker_json(&profile, ShieldMode::Standard, &[]).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    validate_content_blocker_json(&value).unwrap();
    assert!(value.as_array().unwrap().len() > 5);
    let off = compile_content_blocker_json(&profile, ShieldMode::Off, &[]).unwrap();
    assert_eq!(off, "[]");
}

#[test]
fn private_window_never_writes_overrides_or_cache() {
    let dir = temp_dir("gork-adblock-private");
    let mut runtime = AdblockRuntime::load(&dir, true);
    runtime.profile_mut().global_mode = ShieldMode::Aggressive;
    runtime
        .profile_mut()
        .set_site_override("private.example", Some(ShieldMode::Off));
    runtime.persist(&dir).unwrap();
    runtime.write_cache(&dir).unwrap();
    assert!(!dir.join("adblock.json").exists());
    assert!(!dir.join("adblock").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn normal_profile_persists_atomically_and_reloads() {
    let dir = temp_dir("gork-adblock-persist");
    let mut runtime = AdblockRuntime::load(&dir, false);
    runtime.profile_mut().global_mode = ShieldMode::Aggressive;
    runtime.profile_mut().custom_lists.push(CustomList {
        url: "https://example.invalid/list.txt".into(),
        enabled: true,
    });
    runtime.persist(&dir).unwrap();
    assert!(dir.join("adblock.json").exists());
    assert!(dir.join("adblock").join("engine.bin").exists());
    let loaded = AdblockProfile::load(&dir);
    assert_eq!(loaded.global_mode, ShieldMode::Aggressive);
    assert_eq!(loaded.custom_lists.len(), 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn loopback_fixture_blocks_when_shield_on_and_allows_when_off() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = serve_fixture(stream);
        }
    });

    let page = format!("http://{addr}/fixture.html");
    let html = http_get(&page);
    assert!(html.contains("ad-banner"));
    assert!(html.contains("ad-banner.js"));
    assert!(html.contains("pixel.gif"));
    assert!(html.contains("/tracker"));

    let runtime = AdblockRuntime::bundled();
    let script = format!("http://{addr}/ad-banner.js");
    let pixel = format!("http://{addr}/pixel.gif");
    let tracker = format!("http://{addr}/tracker");
    assert!(runtime.check_network(&script, &page, "script").blocked);
    assert!(runtime.check_network(&pixel, &page, "image").blocked);
    assert!(
        runtime
            .check_network(&tracker, &page, "xmlhttprequest")
            .blocked
    );
    let css = runtime.cosmetic_css(&page);
    assert!(css.contains(".ad-banner"));

    let mut off = AdblockRuntime::bundled();
    off.profile_mut()
        .set_site_override("127.0.0.1", Some(ShieldMode::Off));
    assert!(!off.check_network(&script, &page, "script").blocked);
    assert!(off.cosmetic_css(&page).is_empty());

    // Loopback fixture never contacts the public internet.
    assert!(page.starts_with("http://127.0.0.1:"));
}

fn serve_fixture(mut stream: TcpStream) -> std::io::Result<()> {
    let mut buf = [0u8; 1024];
    let n = stream.read(&mut buf)?;
    let req = String::from_utf8_lossy(&buf[..n]);
    let path = req.split_whitespace().nth(1).unwrap_or("/");
    let (status, body, mime) = match path {
        "/fixture.html" => (
            "200 OK",
            "<html><body><div class=\"ad-banner\">ad</div>\
             <script src=\"/ad-banner.js\"></script>\
             <img src=\"/pixel.gif\">\
             <script>fetch('/tracker')</script></body></html>",
            "text/html",
        ),
        "/ad-banner.js" => ("200 OK", "window.__ad=1;", "application/javascript"),
        "/pixel.gif" => ("200 OK", "GIF89a", "image/gif"),
        "/tracker" => ("200 OK", "tracked", "text/plain"),
        _ => ("404 Not Found", "missing", "text/plain"),
    };
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes())
}

fn http_get(url: &str) -> String {
    let rest = url.strip_prefix("http://").unwrap();
    let (hostport, path) = rest.split_once('/').unwrap();
    let mut stream = TcpStream::connect(hostport).unwrap();
    let req = format!("GET /{path} HTTP/1.1\r\nHost: {hostport}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).unwrap();
    let mut body = String::new();
    stream.read_to_string(&mut body).unwrap();
    body
}
