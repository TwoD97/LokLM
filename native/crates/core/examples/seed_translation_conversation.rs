//! Seed one bounded synthetic conversation into a copied synthetic vault so the
//! native Translation harness can exercise the chat translate panel. No model,
//! network or personal data; the committed fixtures are never written.
//! Usage: seed_translation_conversation <vault-dir> <credentials-json>
use loklm_core::{session::Sessions, store::Store, vault::Vault};
use serde_json::{Value, json};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, vault_dir, credentials] = args.as_slice() else {
        return Err("usage: seed_translation_conversation <vault-dir> <credentials-json>".into());
    };
    let credentials: Value = serde_json::from_str(&std::fs::read_to_string(credentials)?)?;
    let password = credentials["password"]
        .as_str()
        .ok_or("credentials need a password")?;
    let workspace = credentials["workspaceId"]
        .as_u64()
        .ok_or("credentials need a workspaceId")?;
    let vault_dir = Path::new(vault_dir);
    let vault = Vault::open(&vault_dir.join("loklm.vault"), password.as_bytes())?;
    let (dir, key) = vault.workspace_key(workspace)?;
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch())?;
    let ticket = sessions.ticket()?;
    let mut store = Store::open(
        &vault_dir.join("workspaces").join(dir).join("meta.db"),
        &key,
        false,
    )?;
    let document = store
        .list(&ticket)?
        .first()
        .map(|row| row.id)
        .ok_or("fixture workspace has no document")?;
    let page = store.document_page(document, 0, None, &ticket)?;
    let chunk = page
        .chunks
        .first()
        .cloned()
        .ok_or("fixture document has no chunk")?;
    let conversation = store.create_conversation("Translate acceptance", &ticket)?;
    store.append_user_message(conversation, "Synthetic translation question", &ticket)?;
    let content = format!(
        "**Synthetic translation answer** ALPHA-19 [doc:{}, chunk:{}] bleibt.",
        chunk.document_id, chunk.chunk_id
    );
    let answer = store.append_assistant_message(conversation, &content, &[chunk], &ticket)?;
    println!(
        "{}",
        json!({"conversation":conversation,"answer":answer,"content":content})
    );
    Ok(())
}
