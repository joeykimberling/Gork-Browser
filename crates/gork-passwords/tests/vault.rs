use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use gork_passwords::{
    origins_match, parse_apple_passwords_csv, Credential, PasswordProvider, PasswordVault,
    TestCipher, VAULT_FILE_NAME,
};

fn temp_dir() -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("gork-pw-itest-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn strict_https_origin_matching_rejects_spoofing() {
    assert!(origins_match(
        "https://example.com/login",
        "https://EXAMPLE.com:443/"
    ));
    assert!(!origins_match("http://example.com", "https://example.com"));
    assert!(!origins_match(
        "https://evil-example.com",
        "https://example.com"
    ));
    assert!(!origins_match(
        "https://example.com:8443",
        "https://example.com"
    ));
    assert!(!origins_match("about:blank", "https://example.com"));
    assert!(!origins_match("file:///tmp", "https://example.com"));
    assert!(!origins_match("javascript:alert(1)", "https://example.com"));
}

#[test]
fn csv_import_and_debug_redaction() {
    let csv = "Title,URL,Username,Password,Notes,OTPAuth\n\
\"Acme, LLC\",https://acme.test,ada,\"s3cret,\"\"x\"\"\",note,\n";
    let rows = parse_apple_passwords_csv(csv).unwrap();
    assert_eq!(rows[0].password, "s3cret,\"x\"");
    let rendered = format!("{:?}", rows[0]);
    assert!(!rendered.contains("s3cret"));
    assert!(rendered.contains("[REDACTED]"));
}

#[test]
fn bare_idn_csv_import_does_not_panic() {
    let csv = "Title,URL,Username,Password\nJP,日本語.jp,ada,pw\n";
    let rows = parse_apple_passwords_csv(csv).unwrap();
    assert_eq!(rows.len(), 1);
    assert!(origins_match("https://日本語.jp/login", &rows[0].url));
}

#[test]
fn matching_for_url_count_and_clear() {
    let dir = temp_dir();
    let mut vault = PasswordVault::open_with_cipher(&dir, Box::new(TestCipher)).unwrap();
    vault
        .import_csv(
            "Title,URL,Username,Password\n\
Example,https://example.com,ada,one\n\
Example,https://example.com,bob,two\n",
        )
        .unwrap();
    assert_eq!(vault.count(), 2);
    assert_eq!(PasswordProvider::count(&vault), 2);
    let matches = vault.matching_for_url("https://example.com");
    assert_eq!(matches.len(), 2);
    assert!(matches
        .iter()
        .all(|row| row.source == "Apple Passwords CSV"));
    vault.clear().unwrap();
    assert_eq!(vault.count(), 0);
    assert!(!dir.join(VAULT_FILE_NAME).exists());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn stray_bak_and_tmp_are_removed_on_clear() {
    let dir = temp_dir();
    fs::write(dir.join(VAULT_FILE_NAME), b"corrupt").unwrap();
    fs::write(dir.join(format!("{VAULT_FILE_NAME}.bak")), b"bak").unwrap();
    fs::write(dir.join(format!("{VAULT_FILE_NAME}.tmp")), b"tmp").unwrap();
    PasswordVault::remove_vault_file(&dir).unwrap();
    assert!(!dir.join(VAULT_FILE_NAME).exists());
    assert!(!dir.join(format!("{VAULT_FILE_NAME}.bak")).exists());
    assert!(!dir.join(format!("{VAULT_FILE_NAME}.tmp")).exists());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn redirect_origin_matching_uses_committed_https_host() {
    assert!(origins_match(
        "https://example.com/login",
        "https://example.com"
    ));
    assert!(!origins_match(
        "https://www.example.com/",
        "https://example.com/login"
    ));
}

#[test]
fn credential_debug_never_prints_password() {
    let entry = Credential {
        title: "T".into(),
        url: "https://example.com".into(),
        username: "u".into(),
        password: "leak-me-now".into(),
        notes: "do-not-log-notes".into(),
        otp_auth: "otpauth://totp/x?secret=OTPLEAK".into(),
        totp_secret: String::new(),
    };
    let rendered = format!("{entry:?}");
    assert!(!rendered.contains("leak-me-now"));
    assert!(!rendered.contains("do-not-log-notes"));
    assert!(!rendered.contains("OTPLEAK"));
}
