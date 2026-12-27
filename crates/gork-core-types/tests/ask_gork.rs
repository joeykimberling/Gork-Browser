use gork_core_types::ask_gork::{
    ask_gork_button_rects, ask_gork_visible_button_overlap, build_question_prompt,
    build_summarize_prompt, grok_prompt_url, parse_session_record, plan_grok_handoff,
    session_record_json, truncate_chars, AskGorkMode, AskGorkState, AskGorkSubmitError,
    GrokAuthState, GrokHandoffPlan, PageContext, ASK_GORK_MAX_PAGE_CHARS, GROK_QUERY_URL_MAX_BYTES,
    GROK_SIGN_IN_URL,
};
use gork_core_types::BrowserSession;

#[test]
fn this_page_and_general_are_explicit_modes() {
    assert_eq!(AskGorkMode::ThisPage.label(), "This Page");
    assert_eq!(AskGorkMode::General.label(), "General");
    assert_eq!(AskGorkMode::ThisPage.toggle(), AskGorkMode::General);
}

#[test]
fn general_mode_never_includes_page_context() {
    let mut state = AskGorkState::default();
    state.open_dropdown();
    state.mark_signed_in();
    state.set_mode(AskGorkMode::General);
    state.attach_page_context("Title", "https://example.com", "excerpt");
    state.set_question("Hello");
    let prompt = state.try_submit_question().unwrap();
    assert_eq!(prompt, "Hello");
    assert!(!prompt.contains("Title"));
    assert!(!prompt.contains("https://example.com"));
    assert!(!prompt.contains("excerpt"));
}

#[test]
fn this_page_submit_includes_bounded_context() {
    let mut state = AskGorkState::default();
    state.open_dropdown();
    state.mark_signed_in();
    state.attach_page_context("Docs", "https://example.com/a", "Body text");
    state.set_question("Explain");
    let prompt = state.try_submit_question().unwrap();
    assert!(prompt.contains("Title: Docs"));
    assert!(prompt.contains("URL: https://example.com/a"));
    assert!(prompt.contains("Body text"));
}

#[test]
fn summarize_page_requires_this_page_and_sign_in() {
    let mut state = AskGorkState::default();
    state.open_dropdown();
    state.mark_signed_in();
    state.attach_page_context("Docs", "https://example.com", "Body");
    let prompt = state.try_summarize_page().unwrap();
    assert!(prompt.contains("Summarize this page"));
    state.set_mode(AskGorkMode::General);
    assert_eq!(
        state.try_summarize_page(),
        Err(AskGorkSubmitError::SummarizeRequiresThisPage)
    );
}

#[test]
fn signed_out_gate_blocks_dispatch() {
    let mut state = AskGorkState::default();
    state.open_dropdown();
    state.set_question("Hi");
    assert_eq!(state.auth, GrokAuthState::SignedOut);
    assert!(state.try_submit_question().is_err());
    assert!(state.last_prompt.is_none());
}

#[test]
fn persisted_session_has_no_password_fields() {
    let json = session_record_json(GrokAuthState::SignedIn);
    let lower = json.to_ascii_lowercase();
    assert!(!lower.contains("password"));
    assert!(!lower.contains("token"));
    assert!(parse_session_record(&json).signed_in);
    assert_eq!(GROK_SIGN_IN_URL, "https://grok.com");
}

#[test]
fn helpers_bound_prompt_inputs() {
    let long = "x".repeat(ASK_GORK_MAX_PAGE_CHARS + 8);
    let page = PageContext::bounded("Title", "https://example.com", &long);
    assert_eq!(page.excerpt.chars().count(), ASK_GORK_MAX_PAGE_CHARS);
    let prompt = build_question_prompt(AskGorkMode::ThisPage, "Q", Some(&page));
    assert!(prompt.contains(&page.excerpt));
    let summary = build_summarize_prompt(Some(&page));
    assert!(summary.contains("Page excerpt:"));
    assert_eq!(truncate_chars("abcd", 2), "ab");
}

#[test]
fn grok_url_builder_and_tab_reuse() {
    assert_eq!(grok_prompt_url("Hi"), "https://grok.com/?q=Hi");
    let long = "y".repeat(GROK_QUERY_URL_MAX_BYTES);
    assert_eq!(grok_prompt_url(&long), "https://grok.com");

    let mut session = BrowserSession::default();
    match plan_grok_handoff(&session, "Hi") {
        GrokHandoffPlan::Open { url } => assert_eq!(url, "https://grok.com/?q=Hi"),
        GrokHandoffPlan::Reuse { .. } => panic!("expected a fresh Grok tab"),
    }
    let grok = session.open_tab("https://www.grok.com/");
    match plan_grok_handoff(&session, "Hi") {
        GrokHandoffPlan::Reuse { tab_id } => assert_eq!(tab_id, grok),
        GrokHandoffPlan::Open { .. } => panic!("expected existing Grok tab reuse"),
    }
}

#[test]
fn ask_gork_buttons_do_not_overlap_across_auth_and_mode() {
    for signed_in in [false, true] {
        for mode in [AskGorkMode::ThisPage, AskGorkMode::General] {
            for show_session in [false, true] {
                let rects = ask_gork_button_rects(signed_in, mode, show_session);
                assert!(!ask_gork_visible_button_overlap(rects));
            }
        }
    }
}
