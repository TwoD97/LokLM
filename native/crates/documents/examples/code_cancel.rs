//! Synthetic in-process cancellation/lock check; no filesystem/model/UI access.
use loklm_core::{Error, session::Sessions};
use loklm_documents::code::{CodeParseOptions, parse_code};
use std::time::{Duration, Instant};

fn main() {
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let source = vec![b'x'; 2_000_000];
    let options = CodeParseOptions::default();
    let ticket = sessions.ticket().unwrap();
    let cancelling = ticket.clone();
    let started = Instant::now();
    let result = std::thread::scope(|scope| {
        scope.spawn(move || {
            std::thread::sleep(Duration::from_millis(5));
            cancelling.cancel();
        });
        parse_code(&source, &options, &ticket)
    });
    assert!(matches!(result, Err(Error::Revoked)));
    assert!(started.elapsed() < Duration::from_secs(2));
    let cancelled_ms = started.elapsed().as_millis();
    let ticket = sessions.ticket().unwrap();
    let locking = sessions.clone();
    let started = Instant::now();
    let result = std::thread::scope(|scope| {
        scope.spawn(move || {
            std::thread::sleep(Duration::from_millis(5));
            locking.revoke();
        });
        parse_code(&source, &options, &ticket)
    });
    assert!(matches!(result, Err(Error::Revoked)));
    assert!(started.elapsed() < Duration::from_secs(2));
    let locked_ms = started.elapsed().as_millis();
    sessions.publish(sessions.epoch()).unwrap();
    let parsed = parse_code(b"fn clean() {}\n", &options, &sessions.ticket().unwrap()).unwrap();
    assert_eq!(parsed.chunks[0].text, "fn clean() {}");
    println!(
        "Synthetic code parser cancellation and lock passed; cancel_ms={cancelled_ms}, lock_ms={locked_ms}; subsequent request passed, no source logged"
    );
}
