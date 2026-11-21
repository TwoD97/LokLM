//! Synthetic encrypted-store retrieval capture, without model or personal data.
//! Usage: retrieval_report <source-revision> <lexical|dense|hybrid>
use loklm_core::{
    models::EMBEDDING_DIM,
    retrieval::{RankedHit, fuse_rrf},
    session::{Sessions, Ticket},
    store::{SourceHit, Store},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn reference(hit: &SourceHit) -> Value {
    json!({"chunk_id":hit.chunk_id.to_string(),"document_id":hit.document_id.to_string(),
        "page_from":hit.page_from,"page_to":hit.page_to})
}

fn retrieve(
    store: &Store,
    method: &str,
    scope: &[i64],
    vector: &[f32],
    fingerprint: &str,
    ticket: &Ticket,
) -> loklm_core::Result<Vec<Value>> {
    let lexical = store.search_scoped("needle", 16, scope, ticket)?;
    let dense = store.dense_scoped(vector, fingerprint, 16, scope, ticket)?;
    let ids = match method {
        "lexical" => lexical.iter().map(|h| h.chunk_id).collect::<Vec<_>>(),
        "dense" => dense.iter().map(|h| h.chunk_id).collect(),
        "hybrid" => fuse_rrf(
            &[
                (
                    lexical
                        .iter()
                        .map(|h| RankedHit {
                            chunk_id: h.chunk_id,
                            score: h.score,
                        })
                        .collect(),
                    1.0,
                ),
                (dense, 1.0),
            ],
            16,
        )
        .iter()
        .map(|h| h.chunk_id)
        .collect(),
        _ => unreachable!("validated method"),
    };
    ids.into_iter()
        .map(|id| store.source(id, ticket).map(|h| reference(&h)))
        .collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2
        || args[0].len() != 40
        || !args[0].bytes().all(|c| c.is_ascii_hexdigit())
        || !["lexical", "dense", "hybrid"].contains(&args[1].as_str())
    {
        return Err("Expected exact source revision and lexical|dense|hybrid".into());
    }
    let method = &args[1];
    let root = tempfile::tempdir()?;
    let sessions = Sessions::default();
    sessions.publish(sessions.epoch())?;
    let ticket = sessions.ticket()?;
    let mut store = Store::open(&root.path().join("synthetic.db"), &[81; 32], true)?;
    store.initialize_native_index(&ticket)?;
    let fingerprint = hex::encode(Sha256::digest(b"synthetic-unit-vectors-v1-not-a-model"));
    let mut query = vec![0_f32; EMBEDDING_DIM];
    query[0] = 1.;
    let mut corpus = Vec::new();
    for i in 0..24 {
        let source = format!("synthetic://decoy-{i}");
        corpus.push(json!([source, "Other", "needle"]));
        let id = store.import_text(&source, "Other", "needle", &ticket)?;
        let chunk = store.document_page(id, 0, None, &ticket)?.chunks[0].chunk_id;
        store.put_vector_for_input(
            &store.embedding_input(chunk, &ticket)?,
            &fingerprint,
            &query,
            &ticket,
        )?;
    }
    let text = format!("needle {}", "background ".repeat(70));
    corpus.push(json!(["synthetic://selected", "Selected", text]));
    let selected = store.import_text("synthetic://selected", "Selected", &text, &ticket)?;
    let selected_hit = store
        .document_page(selected, 0, None, &ticket)?
        .chunks
        .remove(0);
    let mut weaker = vec![0_f32; EMBEDDING_DIM];
    weaker[0] = 0.6;
    weaker[1] = 0.8;
    store.put_vector_for_input(
        &store.embedding_input(selected_hit.chunk_id, &ticket)?,
        &fingerprint,
        &weaker,
        &ticket,
    )?;
    // Assert this fixture actually distinguishes scope-before-limit from the old order.
    let global = retrieve(&store, method, &[], &query, &fingerprint, &ticket)?;
    let selected_label = selected.to_string();
    assert!(
        global
            .iter()
            .all(|h| h["document_id"].as_str() != Some(selected_label.as_str()))
    );
    let selected_results = retrieve(&store, method, &[selected], &query, &fingerprint, &ticket)?;
    let missing_results = retrieve(&store, method, &[999999], &query, &fingerprint, &ticket)?;
    let mut cases = vec![
        json!({"case_id":"scoped-candidate-starvation","status":"ok","scope":[selected.to_string()],
            "expected":[reference(&selected_hit)],"hits":selected_results}),
        json!({"case_id":"missing-scope-no-widening","status":"ok","scope":["999999"],"expected":[],"hits":missing_results}),
    ];
    store.remove_document(selected, &ticket)?;
    cases.push(
        json!({"case_id":"removed-source-no-widening","status":"ok","scope":[selected.to_string()],
        "expected":[],"hits":retrieve(&store,method,&[selected],&query,&fingerprint,&ticket)?}),
    );
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"version":1,"k":16,
        "identity":{"corpus_sha256":hex::encode(Sha256::digest(serde_json::to_vec(&corpus)?)),
            "index_fingerprint":fingerprint,"source_revision":args[0],"method":method,"data_kind":"synthetic"},
        "cases":cases}))?
    );
    Ok(())
}
