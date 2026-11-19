//! Explicit synthetic HTML worker checks; no Tauri, browser, models or network.
use loklm_core::{Error, session::Sessions};
use loklm_documents::{HTML_WORKER_ARGUMENT, INPUT_LIMIT, parse_html_isolated};

fn main() {
    if std::env::args().nth(1).as_deref() == Some(HTML_WORKER_ARGUMENT) {
        std::process::exit(loklm_documents::html_worker_main());
    }
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../tests/fixtures/original-html-source.json")).unwrap();
    let mut checked = 0;
    for case in fixture["cases"].as_array().unwrap().iter().take(10) {
        let bytes: Vec<u8> = serde_json::from_value(case["bytes"].clone()).unwrap();
        let parsed = parse_html_isolated(&bytes, &ticket).unwrap();
        assert_eq!(parsed.text, case["expected"]["fullText"].as_str().unwrap());
        checked += 1;
    }
    assert!(parse_html_isolated(&vec![b'x'; INPUT_LIMIT + 1], &ticket).is_err());
    assert!(parse_html_isolated(&vec![0xff; INPUT_LIMIT / 3 + 1], &ticket).is_err());
    let cancelled = sessions.ticket().unwrap();
    cancelled.cancel();
    assert!(matches!(
        parse_html_isolated(b"source", &cancelled),
        Err(Error::Revoked)
    ));
    let locked = sessions.ticket().unwrap();
    sessions.revoke();
    assert!(matches!(
        parse_html_isolated(b"source", &locked),
        Err(Error::Revoked)
    ));
    println!(
        "{checked} original HTML source worker cases, input/output bounds, pre-cancellation and locked-session checks passed; no source content logged"
    );
}
