#![cfg(feature = "storage")]
use loklm_core::{organizer::Kind, session::Sessions, vault::Vault};
use serde_json::{Value, json};
use std::path::Path;

fn vault() -> Vault {
    // Original application-generated synthetic fixture, no user's account.
    let credentials: Value =
        serde_json::from_str(include_str!("fixtures/synthetic-credentials.json")).unwrap();
    Vault::open(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/original-v6.vault"),
        credentials["password"].as_str().unwrap().as_bytes(),
    )
    .unwrap()
}
#[test]
fn reads_actual_original_snapshot_and_matches_original_validation() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/original-organizer-v1.json")).unwrap();
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("loklm.vault");
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let mut vault = vault();
    vault.body["kv"]["organizer.v1"] = json!(fixture["snapshot"].to_string());
    assert_eq!(vault.organizer(&ticket).unwrap(), fixture["snapshot"]);
    for probe in fixture["probes"].as_array().unwrap() {
        let kind = serde_json::from_value(probe["kind"].clone()).unwrap();
        let result = vault.save_organizer(kind, &probe["input"], &path, &ticket);
        assert_eq!(result.is_ok(), probe["accepted"] == true, "{probe}");
        if let Ok(mut saved) = result {
            for key in ["id", "revision", "createdAt", "updatedAt"] {
                saved.as_object_mut().unwrap().remove(key);
            }
            assert_eq!(saved, probe["fields"]);
        }
    }
    assert_eq!(
        vault.organizer(&ticket).unwrap()["tasks"][0],
        fixture["snapshot"]["tasks"][0]
    );
    assert_eq!(
        vault.organizer(&ticket).unwrap()["events"][0],
        fixture["snapshot"]["events"][0]
    );
}
#[test]
fn original_schema_encrypted_roundtrip_conflicts_and_failure_preserve_state() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("loklm.vault");
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let mut vault = vault();
    vault.body["kv"]["other"] = json!("preserved");
    vault.persist(&path).unwrap();
    let saved=vault.save_organizer(Kind::Notes,&json!({"title":"  Synthetic note  ","body":"PRIVATE-NOTE-47\n😀 <script>literal</script>"}),&path,&ticket).unwrap();
    assert_eq!(saved["title"], "Synthetic note");
    assert_eq!(saved["revision"], 1);
    let task = vault
        .save_organizer(
            Kind::Tasks,
            &json!({"title":"Task","completed":false,"dueDate":"2028-02-29"}),
            &path,
            &ticket,
        )
        .unwrap();
    let event=vault.save_organizer(Kind::Events,&json!({"title":"Meeting","date":"2028-02-29","startTime":"09:00","endTime":"10:00","details":"local calendar only"}),&path,&ticket).unwrap();
    let mut input = saved.clone();
    input["body"] = json!("Updated");
    let updated = vault
        .save_organizer(Kind::Notes, &input, &path, &ticket)
        .unwrap();
    assert_eq!(updated["revision"], 2);
    assert_eq!(updated["createdAt"], saved["createdAt"]);
    let before = vault.body.clone();
    let bytes = std::fs::read(&path).unwrap();
    assert!(
        vault
            .save_organizer(Kind::Notes, &saved, &path, &ticket)
            .is_err()
    );
    assert!(
        vault
            .delete_organizer(Kind::Notes, &saved, &path, &ticket)
            .is_err()
    );
    std::fs::write(root.path().join("blocked"), b"blocker").unwrap();
    assert!(
        vault
            .delete_organizer(
                Kind::Notes,
                &updated,
                &root.path().join("blocked/fail"),
                &ticket
            )
            .is_err()
    );
    assert_eq!(vault.body, before);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    let creds: Value =
        serde_json::from_str(include_str!("fixtures/synthetic-credentials.json")).unwrap();
    let reopened = Vault::open(&path, creds["password"].as_str().unwrap().as_bytes()).unwrap();
    let snapshot = reopened.organizer(&ticket).unwrap();
    assert_eq!(snapshot["notes"][0], updated);
    assert_eq!(snapshot["tasks"][0], task);
    assert_eq!(snapshot["events"][0], event);
    assert_eq!(reopened.body["kv"]["other"], "preserved");
    assert!(!bytes.windows(7).any(|w| w == b"Updated"));
    vault
        .delete_organizer(Kind::Notes, &updated, &path, &ticket)
        .unwrap();
    assert_eq!(vault.organizer(&ticket).unwrap()["notes"], json!([]));
    let before = vault.body.clone();
    ticket.cancel();
    assert!(vault.organizer(&ticket).is_err());
    assert!(
        vault
            .delete_organizer(Kind::Tasks, &task, &path, &ticket)
            .is_err()
    );
    assert_eq!(vault.body, before);
}

#[test]
fn original_limits_dates_corruption_and_utf16_boundaries() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("loklm.vault");
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let mut vault = vault();
    for input in [
        json!({"title":" ","body":""}),
        json!({"title":"😀".repeat(101),"body":""}),
        json!({"title":"Valid","body":"\0"}),
        json!({"title":"Valid","body":"","revision":1}),
        json!({"title":"Valid","body":"","id":null}),
    ] {
        let before = vault.body.clone();
        assert!(
            vault
                .save_organizer(Kind::Notes, &input, &path, &ticket)
                .is_err()
        );
        assert_eq!(vault.body, before);
    }
    let saved = vault
        .save_organizer(
            Kind::Notes,
            &json!({"title":format!("\u{feff}{}\u{feff}","😀".repeat(99)),"body":" "}),
            &path,
            &ticket,
        )
        .unwrap();
    assert_eq!(saved["title"], "😀".repeat(99));
    assert_eq!(saved["body"], " ");
    for date in [
        "2027-02-29",
        "2028-02-30",
        "0000-01-01",
        "2028-13-01",
        "2028-01-00",
        "2028-1-1",
    ] {
        assert!(
            vault
                .save_organizer(
                    Kind::Tasks,
                    &json!({"title":"Task","completed":false,"dueDate":date}),
                    &path,
                    &ticket
                )
                .is_err()
        );
    }
    for (start, end) in [("10:00", "10:00"), ("23:00", "01:00"), ("24:00", "25:00")] {
        assert!(vault.save_organizer(Kind::Events,&json!({"title":"Event","date":"2028-02-29","startTime":start,"endTime":end,"details":""}),&path,&ticket).is_err());
    }
    let raw = vault.body["kv"]["organizer.v1"].clone();
    let snapshot: Value = serde_json::from_str(raw.as_str().unwrap()).unwrap();
    for stamp in [
        "2026-11-30T00:00:00Z",
        "2026-11-30T24:00:00.000Z",
        "2026-02-30T00:00:00.000Z",
        "+002026-11-30T00:00:00.000Z",
    ] {
        let mut s = snapshot.clone();
        s["notes"][0]["createdAt"] = json!(stamp);
        vault.body["kv"]["organizer.v1"] = json!(s.to_string());
        assert!(vault.organizer(&ticket).is_err());
    }
    for stamp in [
        "0000-01-01T00:00:00.000Z",
        "-271821-04-20T00:00:00.000Z",
        "+275760-09-13T00:00:00.000Z",
    ] {
        let mut s = snapshot.clone();
        s["notes"][0]["createdAt"] = json!(stamp);
        vault.body["kv"]["organizer.v1"] = json!(s.to_string());
        assert!(vault.organizer(&ticket).is_ok(), "{stamp}");
    }
    let mut duplicate = snapshot.clone();
    duplicate["notes"].as_array_mut().unwrap().push(saved);
    vault.body["kv"]["organizer.v1"] = json!(duplicate.to_string());
    assert!(vault.organizer(&ticket).is_err());
    for raw in [
        json!("not-json"),
        json!("{\"schemaVersion\":2}"),
        json!(null),
    ] {
        vault.body["kv"]["organizer.v1"] = raw.clone();
        assert!(
            vault
                .save_organizer(
                    Kind::Notes,
                    &json!({"title":"New","body":""}),
                    &path,
                    &ticket
                )
                .is_err()
        );
        assert_eq!(vault.body["kv"]["organizer.v1"], raw);
    }
}
