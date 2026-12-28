use gork_core_types::{parse_cli, CliError};

#[test]
fn parses_required_qa_flags_and_positional_url() {
    let args = parse_cli([
        "--qa-mode",
        "--user-data-dir=C:\\qa\\profile",
        "--crash-dump-dir=C:\\qa\\dumps",
        "--feedback-endpoint=http://127.0.0.1:9",
        "--qa-crash-ui",
        "--qa-crash-web",
        "http://127.0.0.1:8080/smoke.html",
    ])
    .unwrap();

    assert!(args.qa_mode);
    assert_eq!(
        args.user_data_dir.unwrap().to_string_lossy(),
        "C:\\qa\\profile"
    );
    assert_eq!(
        args.crash_dump_dir.unwrap().to_string_lossy(),
        "C:\\qa\\dumps"
    );
    assert_eq!(
        args.feedback_endpoint.as_deref(),
        Some("http://127.0.0.1:9")
    );
    assert!(args.qa_crash_ui);
    assert!(args.qa_crash_web);
    assert_eq!(
        args.url.as_deref(),
        Some("http://127.0.0.1:8080/smoke.html")
    );
}

#[test]
fn accepts_space_separated_flag_values() {
    let args = parse_cli(["--user-data-dir", "/tmp/gork-profile", "https://kagi.com"]).unwrap();
    assert_eq!(
        args.user_data_dir.unwrap().to_string_lossy(),
        "/tmp/gork-profile"
    );
    assert_eq!(args.url.as_deref(), Some("https://kagi.com"));
}

#[test]
fn rejects_engine_flag() {
    assert_eq!(
        parse_cli(["--engine=webkit"]).unwrap_err(),
        CliError::EngineFlagRejected
    );
    assert_eq!(
        parse_cli(["--engine", "blink"]).unwrap_err(),
        CliError::EngineFlagRejected
    );
}

#[test]
fn feedback_endpoint_and_crash_hooks_are_qa_only() {
    assert_eq!(
        parse_cli(["--feedback-endpoint=http://127.0.0.1:9"]).unwrap_err(),
        CliError::QaOnlyFlag("--feedback-endpoint")
    );
    assert_eq!(
        parse_cli(["--qa-crash-ui"]).unwrap_err(),
        CliError::QaOnlyFlag("--qa-crash-ui")
    );
    assert_eq!(
        parse_cli(["--qa-crash-web"]).unwrap_err(),
        CliError::QaOnlyFlag("--qa-crash-web")
    );
}

#[test]
fn rejects_unknown_flags() {
    assert!(matches!(
        parse_cli(["--not-a-flag"]),
        Err(CliError::UnknownFlag(_))
    ));
}

#[test]
fn parses_qa_adblock_verify_report_path() {
    let args = parse_cli(["--qa-adblock-verify", "C:\\qa\\adblock-report.json"]).unwrap();
    assert_eq!(
        args.qa_adblock_verify.unwrap().to_string_lossy(),
        "C:\\qa\\adblock-report.json"
    );
    let inline = parse_cli(["--qa-adblock-verify=report.json"]).unwrap();
    assert_eq!(
        inline.qa_adblock_verify.unwrap().to_string_lossy(),
        "report.json"
    );
    assert_eq!(
        parse_cli(["--qa-adblock-verify"]).unwrap_err(),
        CliError::MissingValue("qa-adblock-verify")
    );
}
