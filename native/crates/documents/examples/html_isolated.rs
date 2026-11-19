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
    sessions.publish(sessions.epoch()).unwrap();
    // Admitted source, with JSON escaping expansion in the private pipe. The
    // worker is the production worker, without artificial delays or test hooks.
    let bytes = vec![0; INPUT_LIMIT];
    let cancel_ticket = sessions.ticket().unwrap();
    let cancelling = cancel_ticket.clone();
    let started = std::time::Instant::now();
    let result = std::thread::scope(|scope| {
        scope.spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(25));
            cancelling.cancel();
        });
        parse_html_isolated(&bytes, &cancel_ticket)
    });
    assert!(matches!(result, Err(Error::Revoked)));
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
    let cancel_ms = started.elapsed().as_millis();
    let lock_ticket = sessions.ticket().unwrap();
    let locking = sessions.clone();
    let started = std::time::Instant::now();
    let result = std::thread::scope(|scope| {
        scope.spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(25));
            locking.revoke();
        });
        parse_html_isolated(&bytes, &lock_ticket)
    });
    assert!(matches!(result, Err(Error::Revoked)));
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
    let lock_ms = started.elapsed().as_millis();
    sessions.publish(sessions.epoch()).unwrap();
    assert_eq!(
        parse_html_isolated(b"clean subsequent request", &sessions.ticket().unwrap())
            .unwrap()
            .text,
        "clean subsequent request"
    );
    println!(
        "{checked} original HTML source worker cases, input/output bounds, pre-cancel/lock and concurrent cancel/lock passed; cancel_ms={cancel_ms}, lock_ms={lock_ms}; clean subsequent worker passed; no source content logged"
    );
}
