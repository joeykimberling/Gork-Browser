use gork_core_types::ask_gork::{
    format_selection_context, parse_non_streaming_response, AskGorkMemory, SseParser,
    Utf8ChunkDecoder, ASK_GORK_HISTORY_TURN_CAP,
};
use gork_core_types::containers::{
    load_containers, sanitize_container_id, save_containers, ContainerStore, PersistencePolicy,
};
use gork_core_types::save_login::{
    add_never_save_origin, decide_save_login, load_never_save, save_never_save, LoginSubmission,
    NeverSaveStore, SaveLoginDecision, SavedLogin,
};
use gork_core_types::totp::{decode_base32, parse_otpauth, totp_now};
use gork_core_types::{load_session, save_session, BrowserSession, TabId};
use std::fs;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(name);
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::create_dir_all(&dir);
    dir
}

#[test]
fn container_config_persists_and_session_keeps_container_id() {
    let dir = temp_dir("gork-phase10a-containers");
    save_containers(&dir, &ContainerStore::default()).unwrap();
    let loaded = load_containers(&dir);
    assert_eq!(loaded.get("work").unwrap().name, "Work");
    let mut session = BrowserSession::default();
    session.open_tab_in_container("https://work.example", "work");
    save_session(&dir, &session).unwrap();
    let snapshot = load_session(&dir).unwrap();
    let mut restored = BrowserSession::default();
    snapshot.apply_to(&mut restored);
    assert_eq!(restored.active_tab().unwrap().container_id, "work");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn container_id_sanitization_blocks_path_traversal() {
    assert!(sanitize_container_id("../secret").is_none());
    assert!(sanitize_container_id("ok_id-1").is_some());
}

#[test]
fn private_window_zero_persistence_guards() {
    let policy = PersistencePolicy::private();
    assert!(!policy.may_write_history());
    assert!(!policy.may_write_session());
    assert!(!policy.may_write_downloads());
    assert!(!policy.may_write_autocomplete());
    assert!(!policy.may_prompt_save_login());
}

#[test]
fn save_login_duplicate_update_never_save_and_private_suppression() {
    let submission = LoginSubmission {
        origin: "https://bank.example".into(),
        username: "ada".into(),
        password: "one".into(),
    };
    let saved = vec![SavedLogin {
        origin: "https://bank.example".into(),
        username: "ada".into(),
        password: "one".into(),
    }];
    assert_eq!(
        decide_save_login(
            PersistencePolicy::normal(),
            &submission,
            &saved,
            &NeverSaveStore::default()
        ),
        SaveLoginDecision::SkipDuplicate
    );
    let mut changed = submission.clone();
    changed.password = "two".into();
    assert_eq!(
        decide_save_login(
            PersistencePolicy::normal(),
            &changed,
            &saved,
            &NeverSaveStore::default()
        ),
        SaveLoginDecision::PromptUpdate
    );
    let dir = temp_dir("gork-phase10a-never-save");
    let mut never = NeverSaveStore::default();
    add_never_save_origin(&mut never, "https://bank.example");
    save_never_save(&dir, &never).unwrap();
    let loaded = load_never_save(&dir);
    assert_eq!(
        decide_save_login(PersistencePolicy::normal(), &changed, &saved, &loaded),
        SaveLoginDecision::SkipNeverSave
    );
    assert_eq!(
        decide_save_login(
            PersistencePolicy::private(),
            &changed,
            &[],
            &NeverSaveStore::default()
        ),
        SaveLoginDecision::SkipPrivate
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn totp_rfc_vectors_base32_and_otpauth() {
    assert_eq!(
        decode_base32("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap(),
        b"12345678901234567890"
    );
    let parsed = parse_otpauth(
        "otpauth://totp/Demo?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&digits=8&period=30",
    )
    .unwrap();
    assert_eq!(parsed.digits, 8);
    let code = totp_now("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ", 59).unwrap();
    assert_eq!(code.code, "287082");
}

#[test]
fn sse_history_and_selection_helpers() {
    let mut parser = SseParser::default();
    assert_eq!(parser.push("data: hello\n"), vec!["hello".to_string()]);
    assert_eq!(parse_non_streaming_response("{\"text\":\"done\"}"), "done");
    let mut memory = AskGorkMemory::default();
    memory.push_turn(TabId(7), "q", "a");
    memory.push_turn(TabId(8), "q2", "a2");
    memory.clear_tab(TabId(7));
    assert!(memory.history(TabId(7)).is_empty());
    assert_eq!(memory.history(TabId(8)).len(), 2);
    assert_eq!(ASK_GORK_HISTORY_TURN_CAP, 20);
    assert!(format_selection_context("quote me").contains("quote me"));

    let mut decoder = Utf8ChunkDecoder::default();
    let euro = "€".as_bytes();
    assert_eq!(decoder.push(&euro[..1]), "");
    assert_eq!(decoder.push(&euro[1..]), "€");
}

#[test]
fn glance_expand_preserves_container_id() {
    let mut session = BrowserSession::default();
    session.open_tab_in_container("https://work.example", "work");
    session.open_glance(Some("https://docs.example"));
    assert_eq!(session.glance.as_ref().unwrap().container_id, "work");
    let promoted = session.promote_glance_to_tab().unwrap();
    assert_eq!(session.tab(promoted).unwrap().container_id, "work");
}

#[test]
fn glance_split_opens_in_glance_container() {
    let mut session = BrowserSession::default();
    let personal = session.open_tab_in_container("https://personal.example", "personal");
    session.open_tab_in_container("https://work.example", "work");
    session.open_glance(Some("https://docs.example"));
    let glance = session.glance.as_ref().unwrap();
    assert_eq!(glance.container_id, "work");
    let url = glance.url.clone();
    let container = glance.container_id.clone();
    session.dismiss_glance();
    assert!(session.activate(personal));
    let split = session.open_tab_in_container(url, &container);
    assert_eq!(session.tab(split).unwrap().container_id, "work");
}

#[test]
fn gork_ui_sender_view_gating() {
    use gork_core_types::{gork_ui_sender_allowed, GorkUiModal};
    assert!(gork_ui_sender_allowed("ask", GorkUiModal::Ask));
    assert!(!gork_ui_sender_allowed("ask", GorkUiModal::Other));
    assert!(!gork_ui_sender_allowed("settings", GorkUiModal::Other));
}
