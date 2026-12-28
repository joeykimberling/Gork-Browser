use serde::{Deserialize, Serialize};

/// Loopback paths used by `--qa-adblock-verify`. These match bundled starter rules.
pub const QA_PAGE_PATH: &str = "/qa-adblock.html";
pub const QA_SCRIPT_PATH: &str = "/ads/ad-banner.js";
pub const QA_IMAGE_PATH: &str = "/ads/tracking-pixel.gif";
pub const QA_FETCH_PATH: &str = "/ads/tracker";

pub fn qa_fixture_html() -> &'static str {
    r#"<!doctype html>
<html>
<head><meta charset="utf-8"><title>Gork adblock QA</title></head>
<body>
  <div class="ad-banner" id="gork-qa-cosmetic">AD</div>
  <img id="gork-qa-img" src="/ads/tracking-pixel.gif" alt="">
  <script src="/ads/ad-banner.js"></script>
  <script>
    window.__gorkQaFetch = false;
    fetch('/ads/tracker').then(function(){ window.__gorkQaFetch = true; }).catch(function(){});
  </script>
</body>
</html>"#
}

pub fn qa_probe_script() -> &'static str {
    r#"(function(){
      var el = document.getElementById('gork-qa-cosmetic');
      var img = document.getElementById('gork-qa-img');
      var display = el ? String(getComputedStyle(el).display) : 'missing';
      return JSON.stringify({
        scriptLoaded: !!window.__gorkQaAdScript,
        imageLoaded: !!(img && img.naturalWidth > 0),
        fetchLoaded: !!window.__gorkQaFetch,
        cosmeticDisplay: display,
        cosmeticHidden: display === 'none'
      });
    })()"#
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct QaProbe {
    #[serde(rename = "scriptLoaded")]
    pub script_loaded: bool,
    #[serde(rename = "imageLoaded")]
    pub image_loaded: bool,
    #[serde(rename = "fetchLoaded")]
    pub fetch_loaded: bool,
    #[serde(rename = "cosmeticDisplay")]
    pub cosmetic_display: String,
    #[serde(rename = "cosmeticHidden")]
    pub cosmetic_hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QaAdblockReport {
    pub passed: bool,
    pub standard: QaPhaseReport,
    pub off: QaPhaseReport,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QaPhaseReport {
    pub mode: String,
    pub script_blocked: bool,
    pub image_blocked: bool,
    pub fetch_blocked: bool,
    pub cosmetic_hidden: bool,
    pub script_loaded: bool,
    pub image_loaded: bool,
    pub fetch_loaded: bool,
    pub cosmetic_visible: bool,
    pub blocked_count: u32,
    pub server_paths: Vec<String>,
    pub passed: bool,
}

pub fn evaluate_standard_phase(
    probe: &QaProbe,
    blocked_count: u32,
    server_paths: &[String],
) -> QaPhaseReport {
    let script_blocked = !probe.script_loaded && !server_saw(server_paths, QA_SCRIPT_PATH);
    let image_blocked = !probe.image_loaded && !server_saw(server_paths, QA_IMAGE_PATH);
    let fetch_blocked = !probe.fetch_loaded && !server_saw(server_paths, QA_FETCH_PATH);
    let cosmetic_hidden = probe.cosmetic_hidden;
    let passed = script_blocked && image_blocked && fetch_blocked && cosmetic_hidden;
    QaPhaseReport {
        mode: "Standard".into(),
        script_blocked,
        image_blocked,
        fetch_blocked,
        cosmetic_hidden,
        script_loaded: probe.script_loaded,
        image_loaded: probe.image_loaded,
        fetch_loaded: probe.fetch_loaded,
        cosmetic_visible: !probe.cosmetic_hidden,
        blocked_count,
        server_paths: server_paths.to_vec(),
        passed,
    }
}

pub fn evaluate_off_phase(
    probe: &QaProbe,
    blocked_count: u32,
    server_paths: &[String],
) -> QaPhaseReport {
    let script_loaded = probe.script_loaded && server_saw(server_paths, QA_SCRIPT_PATH);
    let image_loaded = probe.image_loaded && server_saw(server_paths, QA_IMAGE_PATH);
    let fetch_loaded = probe.fetch_loaded && server_saw(server_paths, QA_FETCH_PATH);
    let cosmetic_visible = !probe.cosmetic_hidden && probe.cosmetic_display != "missing";
    let passed = script_loaded && image_loaded && fetch_loaded && cosmetic_visible;
    QaPhaseReport {
        mode: "Off".into(),
        script_blocked: !script_loaded,
        image_blocked: !image_loaded,
        fetch_blocked: !fetch_loaded,
        cosmetic_hidden: probe.cosmetic_hidden,
        script_loaded,
        image_loaded,
        fetch_loaded,
        cosmetic_visible,
        blocked_count,
        server_paths: server_paths.to_vec(),
        passed,
    }
}

fn server_saw(paths: &[String], needle: &str) -> bool {
    paths.iter().any(|path| path == needle)
}
