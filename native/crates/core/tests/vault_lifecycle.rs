#![cfg(feature = "storage")]
use loklm_core::{
    session::Sessions,
    vault::{Vault, backup_path},
};
use serde_json::json;

#[test]
fn codebase_classification_persists_without_replacing_workspace_storage() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("loklm.vault");
    let password = b"Synthetic-fixture-47!";
    let phrase = Vault::new_recovery_phrase();
    let mut vault = Vault::create("Synthetic", password, phrase.as_bytes()).unwrap();
    let id = vault.add_workspace("Source project").unwrap();
    vault.persist(&path).unwrap();
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    let before = vault.body["manifest"]["workspaces"][0].clone();
    assert!(vault.classify_workspace_as_codebase(id, &path.join("bad"), &ticket).is_err());
    assert_eq!(vault.body["manifest"]["workspaces"][0], before);
    vault.classify_workspace_as_codebase(id, &path, &ticket).unwrap();
    let reopened = Vault::open(&path, password).unwrap();
    let mut expected = before;
    expected["type"] = json!("codebase");
    assert_eq!(reopened.body["manifest"]["workspaces"][0], expected);
}

#[test]
fn workspace_removal_clears_its_default_and_never_reuses_its_id() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("loklm.vault");
    let password = b"Synthetic-fixture-47!";
    let phrase = Vault::new_recovery_phrase();
    let mut vault = Vault::create("Synthetic", password, phrase.as_bytes()).unwrap();
    let retained = vault.add_workspace("Keep").unwrap();
    let removed = vault.add_workspace("Remove").unwrap();
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    vault.set_default_workspace(Some(removed), &path, &ticket).unwrap();
    let before = vault.body.clone();

    assert!(vault.remove_workspace(removed, "Old name", &path, &ticket).is_err());
    assert!(vault.remove_workspace(removed, "Remove", &path.join("bad"), &ticket).is_err());
    assert_eq!(vault.body, before);
    vault.remove_workspace(removed, "Remove", &path, &ticket).unwrap();
    let mut reopened = Vault::open(&path, password).unwrap();
    assert_eq!(reopened.default_workspace(), None);
    assert_eq!(reopened.startup_workspace(), Some(retained));
    assert!(reopened.workspace_key(removed).is_err());
    assert_eq!(reopened.body["manifest"]["workspaces"][0], before["manifest"]["workspaces"][0]);
    assert!(reopened.add_workspace("Next").unwrap() > removed);
}

#[test]
fn default_workspace_persists_and_falls_back_to_newest_when_cleared() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("loklm.vault");
    let password = b"Synthetic-fixture-47!";
    let phrase = Vault::new_recovery_phrase();
    let mut vault = Vault::create("Synthetic", password, phrase.as_bytes()).unwrap();
    assert_eq!(vault.startup_workspace(), None);
    let first = vault.add_workspace("First").unwrap();
    let second = vault.add_workspace("Second").unwrap();
    vault.body["manifest"]["workspaces"][0]["createdAt"] = json!(1);
    vault.persist(&path).unwrap();
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();

    assert_eq!(vault.startup_workspace(), Some(first));
    assert!(
        vault
            .set_default_workspace(Some(second + 1), &path, &ticket)
            .is_err()
    );
    assert!(
        vault
            .set_default_workspace(Some(second), &path.join("bad"), &ticket)
            .is_err()
    );
    assert_eq!(vault.default_workspace(), Some(first));

    vault.set_default_workspace(Some(second), &path, &ticket).unwrap();
    let mut reopened = Vault::open(&path, password).unwrap();
    assert_eq!(reopened.startup_workspace(), Some(second));
    reopened.set_default_workspace(None, &path, &ticket).unwrap();
    let reopened = Vault::open(&path, password).unwrap();
    assert_eq!(reopened.default_workspace(), None);
    assert_eq!(reopened.startup_workspace(), Some(second));
}

#[test]
fn workspace_rename_changes_only_the_name_and_survives_reopen() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("loklm.vault");
    let password = b"Synthetic-fixture-47!";
    let phrase = Vault::new_recovery_phrase();
    let mut vault = Vault::create("Synthetic", password, phrase.as_bytes()).unwrap();
    let id = vault.add_workspace("Before").unwrap();
    vault.persist(&path).unwrap();
    let mut expected = vault.body.clone();
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();

    assert!(vault.rename_workspace(id, "  ", &path, &ticket).is_err());
    assert!(
        vault
            .rename_workspace(id + 1, "After", &path, &ticket)
            .is_err()
    );
    let unavailable = path.join("loklm.vault");
    assert!(
        vault
            .rename_workspace(id, "After", &unavailable, &ticket)
            .is_err()
    );
    assert_eq!(vault.body, expected);

    vault
        .rename_workspace(id, "  Recherche  ", &path, &ticket)
        .unwrap();
    expected["manifest"]["workspaces"][0]["name"] = json!("Recherche");
    assert_eq!(vault.body, expected);
    assert_eq!(Vault::open(&path, password).unwrap().body, expected);
}

#[test]
fn backup_write_failure_preserves_authoritative_primary() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("loklm.vault");
    let phrase = Vault::new_recovery_phrase();
    let mut vault =
        Vault::create("Synthetic", b"Synthetic-fixture-47!", phrase.as_bytes()).unwrap();
    vault.persist(&path).unwrap();
    let original = std::fs::read(&path).unwrap();
    // All paths belong to this test's newly-created temporary directory.
    std::fs::rename(backup_path(&path), root.path().join("saved-backup")).unwrap();
    std::fs::create_dir(backup_path(&path)).unwrap();
    vault.body["kv"]["next-generation"] = json!("must not replace primary on backup failure");
    assert!(vault.persist(&path).is_err());
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    assert!(
        vault
            .rename_profile("Another user", &path, &ticket)
            .is_err()
    );
    assert_eq!(vault.header.display_name, "Synthetic");
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert_eq!(
        std::fs::read(root.path().join("saved-backup")).unwrap(),
        original
    );
}

#[test]
fn recovery_rotates_credentials_preserves_records_and_rekeys_backup() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("loklm.vault");
    let recovery = Vault::new_recovery_phrase();
    assert_eq!(recovery.split_whitespace().count(), 18);
    let mut v = Vault::create("Synthetic", b"Synthetic-pass-47!", recovery.as_bytes()).unwrap();
    v.add_workspace("Deutsch / English").unwrap();
    v.body["kv"]["future-field"] = json!("keep me");
    v.persist(&path).unwrap();
    let before = v.body.clone();
    drop(v);
    let (reset, new_phrase) =
        Vault::reset_copy(&path, recovery.as_bytes(), b"Replacement-pass-48!").unwrap();
    assert_eq!(reset.body, before);
    reset.persist(&path).unwrap();
    drop(reset);
    assert!(Vault::open(&path, b"Synthetic-pass-47!").is_err());
    assert!(
        Vault::decode(
            &std::fs::read(backup_path(&path)).unwrap(),
            b"Synthetic-pass-47!",
            false
        )
        .is_err()
    );
    assert_eq!(
        Vault::open(&path, b"Replacement-pass-48!").unwrap().body,
        before
    );
    let bytes = std::fs::read(&path).unwrap();
    assert!(Vault::decode(&bytes, recovery.as_bytes(), true).is_err());
    assert_eq!(
        Vault::decode(&bytes, new_phrase.as_bytes(), true)
            .unwrap()
            .body,
        before
    );
}
#[test]
fn legacy_corruption_and_traversal_fail_closed() {
    let mut bytes = include_bytes!("fixtures/original-v6.vault").to_vec();
    bytes[6] = b'5';
    assert!(Vault::decode(&bytes, b"Synthetic-fixture-47!", false).is_err());
    for len in [0, 7, 11, 39] {
        assert!(Vault::decode(&bytes[..len], b"test", false).is_err());
    }
    let mut vault = Vault::decode(
        include_bytes!("fixtures/original-v6.vault"),
        b"Synthetic-fixture-47!",
        false,
    )
    .unwrap();
    vault.body["manifest"]["workspaces"][0]["dir"] = json!("../other");
    assert!(vault.workspace_key(1).is_err());
    assert!(vault.workspace_key(999).is_err());
}
#[test]
fn backup_fallback_never_overwrites_damaged_primary() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("loklm.vault");
    std::fs::write(&path, b"damaged primary").unwrap();
    std::fs::write(
        backup_path(&path),
        include_bytes!("fixtures/original-v6.vault"),
    )
    .unwrap();
    let vault = Vault::open(&path, b"Synthetic-fixture-47!").unwrap();
    assert!(vault.loaded_from_backup);
    assert!(vault.persist(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"damaged primary");
}

#[test]
fn profile_recovery_replaces_the_phrase_without_rekeying_the_workspace() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("loklm.vault");
    let password = b"Synthetic-pass-47!";
    let old = Vault::new_recovery_phrase();
    let mut vault = Vault::create("Synthetic", password, old.as_bytes()).unwrap();
    let id = vault.add_workspace("Fixture").unwrap();
    let (_, workspace_key) = vault.workspace_key(id).unwrap();
    vault.header.recovery_lang = "de".into();
    vault.persist(&path).unwrap();
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch()).unwrap();
    let ticket = sessions.ticket().unwrap();
    assert!(matches!(
        vault.regenerate_profile_recovery(b"wrong", &path, &ticket),
        Err(loklm_core::Error::Authentication)
    ));
    let next = vault.regenerate_profile_recovery(password, &path, &ticket).unwrap();
    let words = include_str!("../src/recovery-words-de.txt");
    assert_eq!(next.split_whitespace().count(), 18);
    assert!(next.split_whitespace().all(|word| words.lines().any(|entry| entry == word)));
    let bytes = std::fs::read(&path).unwrap();
    assert!(Vault::decode(&bytes, old.as_bytes(), true).is_err());
    let recovered = Vault::decode(&bytes, next.as_bytes(), true).unwrap();
    assert_eq!(recovered.workspace_key(id).unwrap().1.as_slice(), workspace_key.as_slice());
    assert!(Vault::open(&path, password).is_ok());
}
