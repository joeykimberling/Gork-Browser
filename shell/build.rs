fn main() {
    println!("cargo:rerun-if-changed=gork-browser.manifest");
    println!("cargo:rerun-if-changed=assets/gork-browser.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        embed_windows_resources();
    }
}

#[cfg(windows)]
fn embed_windows_resources() {
    let manifest = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("gork-browser.manifest");
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());

    let mut res = winres::WindowsResource::new();
    res.set_icon("assets/gork-browser.ico");
    res.set("ProductName", "Gork Browser");
    res.set("FileDescription", "Gork Browser");
    if let Err(err) = res.compile() {
        panic!("failed to embed Windows resources: {err}");
    }
}

#[cfg(not(windows))]
fn embed_windows_resources() {}
