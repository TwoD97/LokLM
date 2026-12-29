//! Original Quiz SQL layout. All mutations stay in one encrypted workspace;
//! generation publication and completed-attempt scoring are transactions.
use crate::{
    Error, Result, quiz,
    session::Ticket,
    store::{DocumentRevision, Store, read_document_revision},
};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, sync::Arc};

const MAX_ID: i64 = 9_007_199_254_740_991;
const PAGE: usize = 50;
fn invalid(message: &str) -> Error {
    Error::Invalid(format!("QUIZ: {message}"))
}
fn quiz_name(name: &str) -> Result<&str> {
    let name = name.trim_matches(|c: char| c.is_whitespace() && c != '\u{85}' || c == '\u{feff}');
    if name.is_empty() || name.encode_utf16().count() > 128 || name.contains('\0') {
        return Err(invalid("Quiz name must be 1–128 characters"));
    }
    Ok(name)
}
fn id(value: i64) -> Result<()> {
    if value > 0 && value <= MAX_ID {
        Ok(())
    } else {
        Err(invalid("Invalid ID"))
    }
}
fn json_column<T: serde::de::DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<T> {
    let value: String = row.get(index)?;
    serde_json::from_str(&value).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(index, rusqlite::types::Type::Text, Box::new(e))
    })
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deck {
    pub id: i64,
    pub name: String,
    pub document_ids: Vec<i64>,
    pub question_count: usize,
    pub status: String,
    pub error: Option<String>,
    pub language: String,
    pub created_at: i64,
}
impl Deck {
    pub fn output_language(&self) -> Result<quiz::Language> {
        match self.language.as_str() {
            "en" => Ok(quiz::Language::En),
            "de" => Ok(quiz::Language::De),
            _ => Err(invalid("Unsupported stored quiz language")),
        }
    }
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub id: i64,
    pub deck_id: i64,
    pub ordinal: i64,
    pub stem: String,
    pub options: Vec<String>,
    pub correct_index: i64,
    pub explanation: String,
    pub source_chunk_ids: Vec<i64>,
    pub theme_title: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attempt {
    pub id: i64,
    pub deck_id: i64,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub score: Option<i64>,
    pub answers: Value,
}
#[derive(Clone, Debug, Serialize)]
pub struct DeckView {
    pub deck: Deck,
    pub questions: Vec<Question>,
    pub revision: String,
}
#[derive(Clone, Debug)]
pub struct Material {
    documents: Vec<quiz::Document>,
    revisions: Vec<DocumentRevision>,
    owner: Arc<()>,
}
#[derive(Clone)]
pub struct Generation {
    view: DeckView,
    material: Material,
    identity: Arc<()>,
    ticket: Ticket,
}
impl Material {
    pub fn documents(&self) -> &[quiz::Document] {
        &self.documents
    }
}
impl Generation {
    pub fn view(&self) -> &DeckView {
        &self.view
    }
    pub fn material(&self) -> &Material {
        &self.material
    }
}
#[derive(Serialize)]
pub struct StartedAttempt {
    pub attempt: Attempt,
    pub data: DeckView,
}

fn deck(row: &Row<'_>) -> rusqlite::Result<Deck> {
    Ok(Deck {
        id: row.get(0)?,
        name: row.get(1)?,
        document_ids: json_column(row, 2)?,
        question_count: row.get(3)?,
        status: row.get(4)?,
        error: row.get(5)?,
        language: row.get(6)?,
        created_at: row.get(7)?,
    })
}
fn question(row: &Row<'_>) -> rusqlite::Result<Question> {
    Ok(Question {
        id: row.get(0)?,
        deck_id: row.get(1)?,
        ordinal: row.get(2)?,
        stem: row.get(3)?,
        options: json_column(row, 4)?,
        correct_index: row.get(5)?,
        explanation: row.get(6)?,
        source_chunk_ids: json_column(row, 7)?,
        theme_title: row.get(8)?,
    })
}
fn attempt(row: &Row<'_>) -> rusqlite::Result<Attempt> {
    Ok(Attempt {
        id: row.get(0)?,
        deck_id: row.get(1)?,
        started_at: row.get(2)?,
        finished_at: row.get(3)?,
        score: row.get(4)?,
        answers: json_column(row, 5)?,
    })
}
fn read_deck(db: &Connection, deck_id: i64) -> Result<Deck> {
    id(deck_id)?;
    let bytes:usize=db.query_row("SELECT coalesce(sum(length(CAST(name||document_ids||status||coalesce(error,'')||language AS BLOB))),0) FROM quiz_decks WHERE id=?1",[deck_id],|r|r.get(0))?;
    if bytes > quiz::MAX_TEXT_BYTES {
        return Err(invalid("Quiz metadata exceeds bounded read limits"));
    }
    db.query_row("SELECT id,name,document_ids,question_count,status,error,language,created_at FROM quiz_decks WHERE id=?1",[deck_id],deck)
        .optional()?.ok_or_else(||invalid("Quiz no longer exists"))
}
fn read_attempt(db: &Connection, attempt_id: i64) -> Result<Attempt> {
    id(attempt_id)?;
    let bytes: usize = db.query_row(
        "SELECT coalesce(sum(length(CAST(answers AS BLOB))),0) FROM quiz_attempts WHERE id=?1",
        [attempt_id],
        |r| r.get(0),
    )?;
    if bytes > quiz::MAX_TEXT_BYTES {
        return Err(invalid("Attempt exceeds bounded read limits"));
    }
    db.query_row(
        "SELECT id,deck_id,started_at,finished_at,score,answers FROM quiz_attempts WHERE id=?1",
        [attempt_id],
        attempt,
    )
    .optional()?
    .ok_or_else(|| invalid("Attempt no longer exists"))
}
fn view(db: &Connection, deck_id: i64, ticket: &Ticket) -> Result<DeckView> {
    ticket.check()?;
    let deck = read_deck(db, deck_id)?;
    let (count,bytes):(usize,usize)=db.query_row("SELECT count(*),coalesce(sum(length(CAST(stem||options||explanation||source_chunk_ids||theme_title AS BLOB))),0) FROM quiz_questions WHERE deck_id=?1",[deck_id],|r|Ok((r.get(0)?,r.get(1)?)))?;
    if count > quiz::MAX_QUESTIONS || bytes > quiz::MAX_TEXT_BYTES {
        return Err(invalid(
            "Quiz exceeds bounded read limits; saved data is unchanged",
        ));
    }
    let mut statement=db.prepare("SELECT id,deck_id,ordinal,stem,options,correct_index,explanation,source_chunk_ids,theme_title FROM quiz_questions WHERE deck_id=?1 ORDER BY ordinal,id")?;
    let questions = statement
        .query_map([deck_id], question)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    ticket.check()?;
    let revision = hex::encode(Sha256::digest(serde_json::to_vec(&(&deck, &questions))?));
    Ok(DeckView {
        deck,
        questions,
        revision,
    })
}
fn expected(db: &Connection, deck_id: i64, revision: &str, ticket: &Ticket) -> Result<DeckView> {
    let value = view(db, deck_id, ticket)?;
    if value.revision != revision {
        return Err(invalid("Quiz changed; reload before retrying"));
    }
    Ok(value)
}
fn playable(value: &DeckView) -> Result<()> {
    if value.deck.status != "ready"
        || value.questions.is_empty()
        || value.deck.question_count != value.questions.len()
        || value.questions.iter().any(|q| {
            q.options.len() != 4
                || !(0..=3).contains(&q.correct_index)
                || q.options.iter().any(|o| o.trim().is_empty())
        })
    {
        return Err(invalid(
            "This saved quiz cannot start a complete four-option attempt; original data is retained",
        ));
    }
    Ok(())
}
fn selected(ids: &[i64]) -> Result<()> {
    if ids.is_empty() || ids.len() > quiz::MAX_DOCUMENTS {
        return Err(invalid("Select documents within the supported limit"));
    }
    let mut seen = HashSet::new();
    for &value in ids {
        id(value)?;
        if !seen.insert(value) {
            return Err(invalid("Duplicate document selection"));
        }
    }
    Ok(())
}
fn material(db: &Connection, owner: Arc<()>, ids: &[i64], ticket: &Ticket) -> Result<Material> {
    selected(ids)?;
    let ids_json = serde_json::to_string(ids)?;
    let (count,bytes):(usize,usize)=db.query_row("SELECT count(*),coalesce(sum(length(CAST(text||coalesce(heading_path,'') AS BLOB))),0) FROM chunks WHERE document_id IN (SELECT value FROM json_each(?1))",[&ids_json],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let title_bytes:usize=db.query_row("SELECT coalesce(sum(length(CAST(title AS BLOB))),0) FROM documents WHERE id IN (SELECT value FROM json_each(?1))",[&ids_json],|r|r.get(0))?;
    if count > quiz::MAX_CHUNKS || bytes.saturating_add(title_bytes) > quiz::MAX_TEXT_BYTES {
        return Err(invalid(
            "Selected material exceeds limits; nothing was sliced",
        ));
    }
    let mut documents = Vec::new();
    let mut revisions = Vec::new();
    for &doc_id in ids {
        ticket.check()?;
        let revision = read_document_revision(db, doc_id, owner.clone(), ticket)?;
        let status: String =
            db.query_row("SELECT status FROM documents WHERE id=?1", [doc_id], |r| {
                r.get(0)
            })?;
        if status != "ready" {
            return Err(invalid("A selected document is not ready"));
        }
        let mut statement=db.prepare("SELECT id,document_id,ordinal,text,token_count,page_from,page_to,heading_path,language FROM chunks WHERE document_id=?1 ORDER BY ordinal,id")?;
        let chunks = statement
            .query_map([doc_id], |r| {
                let heading: Option<String> = r.get(7)?;
                let heading_path = heading
                    .map(|v| {
                        serde_json::from_str(&v).map_err(|e| {
                            rusqlite::Error::FromSqlConversionFailure(
                                7,
                                rusqlite::types::Type::Text,
                                Box::new(e),
                            )
                        })
                    })
                    .transpose()?;
                Ok(quiz::Chunk {
                    id: r.get(0)?,
                    document_id: r.get(1)?,
                    ordinal: r.get(2)?,
                    text: r.get(3)?,
                    token_count: r.get(4)?,
                    page_from: r.get(5)?,
                    page_to: r.get(6)?,
                    heading_path,
                    language: r.get(8)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        documents.push(quiz::Document {
            doc_id,
            doc_title: revision.title().into(),
            chunks,
        });
        revisions.push(revision);
    }
    quiz::plan_quiz(&documents).map_err(|e| invalid(&e.to_string()))?;
    Ok(Material {
        documents,
        revisions,
        owner,
    })
}
fn language(material: &Material, requested: &str) -> Result<&'static str> {
    match requested {
        "de" => return Ok("de"),
        "en" => return Ok("en"),
        "auto" => {}
        _ => return Err(invalid("Unknown quiz language")),
    }
    // QuizService.ts uses a literal character class and non-Unicode JS /i
    // word tests. Unicode folding would also match ẞ and the long s in iſt.
    // The literal ü already covers every spelling of "für" matched there.
    let de = regex::Regex::new(
        r"[äöüÄÖÜß]|(?i-u:\b(der|die|das|und|ist|nicht|auch|sich|mit|dem|den|von|zu)\b)",
    )
    .expect("fixed language pattern");
    let en = regex::Regex::new(r"(?i-u:\b(the|and|of|to|in|is|that|for|with|on|as|by)\b)")
        .expect("fixed language pattern");
    for doc in &material.documents {
        let text = format!(
            "{} {}",
            doc.doc_title,
            doc.chunks.first().map_or("", |c| c.text.as_str())
        );
        // This UTF-16 sample is language detection only, never model input.
        let sample = String::from_utf16_lossy(&text.encode_utf16().take(600).collect::<Vec<_>>());
        if de.is_match(&sample) {
            return Ok("de");
        }
        if en.is_match(&sample) {
            return Ok("en");
        }
    }
    Ok("en")
}

impl Store {
    pub fn quiz_list(&self, offset: usize, ticket: &Ticket) -> Result<Value> {
        ticket.check()?;
        let total: usize = self
            .db
            .query_row("SELECT count(*) FROM quiz_decks", [], |r| r.get(0))?;
        let ready: usize = self.db.query_row(
            "SELECT count(*) FROM quiz_decks WHERE status='ready'", [], |r| r.get(0),
        )?;
        if offset > total {
            return Err(invalid("Quiz page changed; reload"));
        }
        let bytes:usize=self.db.query_row("SELECT coalesce(sum(length(CAST(name||document_ids||status||coalesce(error,'')||language AS BLOB))),0) FROM (SELECT * FROM quiz_decks ORDER BY created_at DESC,id DESC LIMIT ?1 OFFSET ?2)",params![PAGE,offset],|r|r.get(0))?;
        if bytes > quiz::MAX_TEXT_BYTES {
            return Err(invalid("Quiz page exceeds bounded read limits"));
        }
        let mut st=self.db.prepare("SELECT d.id,d.name,d.document_ids,d.question_count,d.status,d.error,d.language,d.created_at,(SELECT count(*) FROM quiz_attempts WHERE deck_id=d.id AND finished_at IS NOT NULL),(SELECT score FROM quiz_attempts WHERE deck_id=d.id AND finished_at IS NOT NULL ORDER BY finished_at DESC,id DESC LIMIT 1),(SELECT finished_at FROM quiz_attempts WHERE deck_id=d.id AND finished_at IS NOT NULL ORDER BY finished_at DESC,id DESC LIMIT 1) FROM quiz_decks d ORDER BY d.created_at DESC,d.id DESC LIMIT ?1 OFFSET ?2")?;
        let rows = st
            .query_map(params![PAGE, offset], |r| {
                Ok((
                    deck(r)?,
                    r.get::<_, usize>(8)?,
                    r.get::<_, Option<i64>>(9)?,
                    r.get::<_, Option<i64>>(10)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let items = rows
            .into_iter()
            .map(|(d, count, score, finished)| {
                let mut v = serde_json::to_value(d)?;
                v["attemptCount"] = json!(count);
                v["lastScore"] = json!(score);
                v["lastFinishedAt"] = json!(finished);
                Ok(v)
            })
            .collect::<Result<Vec<_>>>()?;
        ticket.check()?;
        Ok(json!({"items":items,"total":total,"readyCount":ready,"offset":offset,"pageSize":PAGE}))
    }

    pub fn quiz_merge_candidates(&self, ticket: &Ticket) -> Result<Vec<Deck>> {
        ticket.check()?;
        let (count, bytes): (usize, usize) = self.db.query_row(
            "SELECT count(*),coalesce(sum(length(CAST(name||document_ids||coalesce(error,'')||language AS BLOB))),0) FROM quiz_decks WHERE status='ready'",
            [], |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if count > quiz::MAX_QUESTIONS || bytes > quiz::MAX_TEXT_BYTES {
            return Err(invalid("Ready decks exceed bounded read limits"));
        }
        let mut query = self.db.prepare(
            "SELECT id,name,document_ids,question_count,status,error,language,created_at
             FROM quiz_decks WHERE status='ready' ORDER BY created_at DESC,id DESC",
        )?;
        let mut decks = Vec::with_capacity(count);
        for row in query.query_map([], deck)? {
            ticket.check()?;
            decks.push(row?);
        }
        Ok(decks)
    }

    pub fn quiz_merge(
        &mut self,
        name: &str,
        ids: &[i64],
        shuffle: bool,
        ticket: &Ticket,
    ) -> Result<DeckView> {
        let name = quiz_name(name)?;
        if !(2..=quiz::MAX_QUESTIONS).contains(&ids.len())
            || ids.iter().copied().collect::<HashSet<_>>().len() != ids.len()
        {
            return Err(invalid("Select at least two distinct quizzes"));
        }
        ticket.check()?;
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut questions = Vec::new();
        let mut bytes = 0usize;
        let mut documents = Vec::new();
        let mut seen_documents = HashSet::new();
        let mut language = None;
        for &deck_id in ids {
            let source = view(&tx, deck_id, ticket)?;
            playable(&source)?;
            language.get_or_insert(source.deck.language);
            documents.extend(source.deck.document_ids.into_iter().filter(|id| seen_documents.insert(*id)));
            for question in source.questions {
                ticket.check()?;
                bytes += serde_json::to_vec(&question)?.len();
                if questions.len() == quiz::MAX_QUESTIONS || bytes > quiz::MAX_TEXT_BYTES {
                    return Err(invalid("Merged quiz exceeds bounded storage limits"));
                }
                questions.push(question);
            }
        }
        if shuffle {
            questions.shuffle(&mut rand::thread_rng());
        }
        tx.execute(
            "INSERT INTO quiz_decks(name,document_ids,question_count,status,language) VALUES(?1,?2,?3,'ready',?4)",
            params![name, serde_json::to_string(&documents)?, questions.len(), language],
        )?;
        let merged = tx.last_insert_rowid();
        {
            let mut insert = tx.prepare(
                "INSERT INTO quiz_questions(deck_id,ordinal,stem,options,correct_index,explanation,source_chunk_ids,theme_title)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            )?;
            for (ordinal, q) in questions.into_iter().enumerate() {
                ticket.check()?;
                insert.execute(params![merged, ordinal, q.stem, serde_json::to_string(&q.options)?,
                    q.correct_index, q.explanation, serde_json::to_string(&q.source_chunk_ids)?, q.theme_title])?;
            }
        }
        let result = view(&tx, merged, ticket)?;
        ticket.check()?;
        tx.commit()?;
        Ok(result)
    }
    pub fn quiz_get(&self, deck_id: i64, ticket: &Ticket) -> Result<DeckView> {
        let tx = self.db.unchecked_transaction()?;
        let result = view(&tx, deck_id, ticket)?;
        tx.commit()?;
        ticket.check()?;
        Ok(result)
    }
    pub fn quiz_attempts(&self, deck_id: i64, offset: usize, ticket: &Ticket) -> Result<Value> {
        ticket.check()?;
        read_deck(&self.db, deck_id)?;
        let total: usize = self.db.query_row(
            "SELECT count(*) FROM quiz_attempts WHERE deck_id=?1 AND finished_at IS NOT NULL",
            [deck_id],
            |r| r.get(0),
        )?;
        if offset > total {
            return Err(invalid("History page changed; reload"));
        }
        let bytes:usize=self.db.query_row("SELECT coalesce(sum(length(CAST(answers AS BLOB))),0) FROM (SELECT answers FROM quiz_attempts WHERE deck_id=?1 AND finished_at IS NOT NULL ORDER BY finished_at DESC,started_at DESC,id DESC LIMIT ?2 OFFSET ?3)",params![deck_id,PAGE,offset],|r|r.get(0))?;
        if bytes > quiz::MAX_TEXT_BYTES {
            return Err(invalid("History page exceeds bounded read limits"));
        }
        let mut st=self.db.prepare("SELECT id,deck_id,started_at,finished_at,score,answers FROM quiz_attempts WHERE deck_id=?1 AND finished_at IS NOT NULL ORDER BY finished_at DESC,started_at DESC,id DESC LIMIT ?2 OFFSET ?3")?;
        let rows = st
            .query_map(params![deck_id, PAGE, offset], attempt)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        ticket.check()?;
        Ok(json!({"items":rows,"total":total,"offset":offset,"pageSize":PAGE}))
    }
    pub fn quiz_documents(&self, ticket: &Ticket) -> Result<Value> {
        ticket.check()?;
        let bytes:usize=self.db.query_row("SELECT coalesce(sum(length(CAST(title AS BLOB))),0) FROM documents WHERE status='ready'",[],|r|r.get(0))?;
        if bytes > quiz::MAX_TEXT_BYTES {
            return Err(invalid("Document titles exceed bounded read limits"));
        }
        let mut st = self
            .db
            .prepare("SELECT id,title FROM documents WHERE status='ready' ORDER BY id LIMIT ?1")?;
        let rows = st
            .query_map([quiz::MAX_DOCUMENTS + 1], |r| {
                Ok(json!({"id":r.get::<_,i64>(0)?,"title":r.get::<_,String>(1)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if rows.len() > quiz::MAX_DOCUMENTS {
            return Err(invalid("Ready-document selection exceeds supported limit"));
        }
        ticket.check()?;
        Ok(json!(rows))
    }
    pub fn quiz_estimate(&self, ids: &[i64], ticket: &Ticket) -> Result<Value> {
        let tx = self.db.unchecked_transaction()?;
        let m = material(&tx, self.input_owner(), ids, ticket)?;
        let plan = quiz::plan_quiz(&m.documents).map_err(|e| invalid(&e.to_string()))?;
        tx.commit()?;
        ticket.check()?;
        Ok(json!({"unitCount":plan.units.len(),"questionEstimate":plan.question_estimate()}))
    }
    pub fn quiz_create(
        &mut self,
        name: &str,
        ids: &[i64],
        requested_language: &str,
        ticket: &Ticket,
    ) -> Result<DeckView> {
        let name = quiz_name(name)?;
        let owner = self.input_owner();
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let m = material(&tx, owner, ids, ticket)?;
        let lang = language(&m, requested_language)?;
        tx.execute(
            "INSERT INTO quiz_decks(name,document_ids,question_count,language) VALUES(?1,?2,0,?3)",
            params![name, serde_json::to_string(ids)?, lang],
        )?;
        let result = view(&tx, tx.last_insert_rowid(), ticket)?;
        ticket.check()?;
        tx.commit()?;
        self.quiz_generations
            .lock()
            .map_err(|_| Error::Revoked)?
            .remove(&result.deck.id);
        ticket.check()?;
        Ok(result)
    }
    pub fn quiz_begin_generation(
        &self,
        deck_id: i64,
        revision: &str,
        ticket: &Ticket,
    ) -> Result<Generation> {
        let tx = self.db.unchecked_transaction()?;
        let value = expected(&tx, deck_id, revision, ticket)?;
        if value.deck.status != "generating" || !value.questions.is_empty() {
            return Err(invalid("This quiz is not waiting for generation"));
        }
        let material = material(&tx, self.input_owner(), &value.deck.document_ids, ticket)?;
        tx.commit()?;
        ticket.check()?;
        let mut identities = self.quiz_generations.lock().map_err(|_| Error::Revoked)?;
        if identities.contains_key(&deck_id) {
            return Err(invalid("Generation already owns this quiz"));
        }
        let identity = Arc::new(());
        identities.insert(deck_id, identity.clone());
        Ok(Generation {
            view: value,
            material,
            identity,
            ticket: ticket.clone(),
        })
    }
    pub fn quiz_complete_generation(
        &mut self,
        generation: &Generation,
        questions: &[quiz::UnitQuestion],
        ticket: &Ticket,
    ) -> Result<DeckView> {
        generation.ticket.check()?;
        ticket.check()?;
        if !Arc::ptr_eq(&self.input_owner(), &generation.material.owner) {
            return Err(Error::Revoked);
        }
        if questions.is_empty() || questions.len() > quiz::MAX_QUESTIONS {
            return Err(invalid("No accepted questions or question limit exceeded"));
        }
        let plan =
            quiz::plan_quiz(&generation.material.documents).map_err(|e| invalid(&e.to_string()))?;
        let mut identities = self.quiz_generations.lock().map_err(|_| Error::Revoked)?;
        if !identities
            .get(&generation.view.deck.id)
            .is_some_and(|identity| Arc::ptr_eq(identity, &generation.identity))
        {
            return Err(Error::Revoked);
        }
        let mut seen = HashSet::new();
        let mut bytes = 0usize;
        let mut per_unit = vec![0usize; plan.units.len()];
        for item in questions {
            generation.ticket.check()?;
            ticket.check()?;
            let q = &item.question;
            bytes = bytes
                .checked_add(serde_json::to_vec(item)?.len())
                .ok_or_else(|| invalid("Question byte limit"))?;
            if bytes > quiz::MAX_TEXT_BYTES
                || !(8..=220).contains(&q.stem.chars().count())
                || !(8..=280).contains(&q.explanation.chars().count())
                || q.options
                    .iter()
                    .any(|option| !(1..=140).contains(&option.chars().count()))
                || !seen.insert(quiz::normalize_for_compare(&q.stem))
            {
                return Err(invalid("Invalid, oversized or duplicate accepted question"));
            }
            let (unit_index, unit) = plan
                .units
                .iter()
                .enumerate()
                .find(|(_, unit)| {
                    unit.title == item.theme_title
                        && q.source_chunk_ids
                            .iter()
                            .all(|id| unit.chunks.iter().any(|c| c.id == *id))
                })
                .ok_or_else(|| invalid("Question citations do not belong to its planned unit"))?;
            per_unit[unit_index] += 1;
            if per_unit[unit_index] > quiz::PER_UNIT_MAX_QUESTIONS {
                return Err(invalid("Question count exceeds its unit ceiling"));
            }
            let allowed = unit.chunks.iter().map(|c| c.id).collect::<Vec<_>>();
            // Serialize the original snake_case provider shape; the public
            // Rust Question uses camelCase for renderer transport instead.
            let raw = serde_json::to_string(
                &json!([{"stem":q.stem,"options":q.options,"correct_index":q.correct_index,"explanation":q.explanation,"source_chunk_ids":q.source_chunk_ids}]),
            )?;
            let validated =
                quiz::parse_and_validate(&raw, &allowed).map_err(|e| invalid(&e.to_string()))?;
            if validated.questions.as_slice() != std::slice::from_ref(q)
                || !validated.rejected.is_empty()
            {
                return Err(invalid("Question fails the original validator"));
            }
        }
        let owner = self.input_owner();
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let value = expected(
            &tx,
            generation.view.deck.id,
            &generation.view.revision,
            ticket,
        )?;
        if value.deck.status != "generating" {
            return Err(invalid("Generation was retired"));
        }
        for old in &generation.material.revisions {
            if read_document_revision(&tx, old.document_id(), owner.clone(), ticket)?.digest()
                != old.digest()
            {
                return Err(invalid(
                    "Source changed during generation; retry with current material",
                ));
            }
        }
        for (ordinal, item) in questions.iter().enumerate() {
            generation.ticket.check()?;
            ticket.check()?;
            let q = &item.question;
            tx.execute("INSERT INTO quiz_questions(deck_id,ordinal,stem,options,correct_index,explanation,source_chunk_ids,theme_title) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![value.deck.id,ordinal,q.stem,serde_json::to_string(&q.options)?,q.correct_index,q.explanation,serde_json::to_string(&q.source_chunk_ids)?,item.theme_title])?;
        }
        tx.execute(
            "UPDATE quiz_decks SET question_count=?1,status='ready',error=NULL WHERE id=?2",
            params![questions.len(), value.deck.id],
        )?;
        let result = view(&tx, value.deck.id, ticket)?;
        generation.ticket.check()?;
        ticket.check()?;
        tx.commit()?;
        identities.remove(&value.deck.id);
        ticket.check()?;
        Ok(result)
    }
    pub fn quiz_fail_generation(
        &mut self,
        generation: &Generation,
        message: &str,
        ticket: &Ticket,
    ) -> Result<()> {
        if !Arc::ptr_eq(&self.input_owner(), &generation.material.owner) {
            return Err(Error::Revoked);
        }
        let mut identities = self.quiz_generations.lock().map_err(|_| Error::Revoked)?;
        if !identities
            .get(&generation.view.deck.id)
            .is_some_and(|identity| Arc::ptr_eq(identity, &generation.identity))
        {
            return Err(Error::Revoked);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let value = expected(
            &tx,
            generation.view.deck.id,
            &generation.view.revision,
            ticket,
        )?;
        if value.deck.status != "generating" {
            return Err(invalid("Generation was retired"));
        }
        let message: String = message.chars().take(1000).collect();
        tx.execute(
            "UPDATE quiz_decks SET status='failed',error=?1 WHERE id=?2",
            params![message, value.deck.id],
        )?;
        ticket.check()?;
        tx.commit()?;
        identities.remove(&value.deck.id);
        ticket.check()
    }
    /// Runtime uses this only for an admitted, unowned preflight failure.
    pub fn quiz_fail_pending(
        &mut self,
        deck_id: i64,
        revision: &str,
        message: &str,
        ticket: &Ticket,
    ) -> Result<()> {
        if self
            .quiz_generations
            .lock()
            .map_err(|_| Error::Revoked)?
            .contains_key(&deck_id)
        {
            return Err(invalid(
                "An owned generation must use its own cleanup identity",
            ));
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let value = expected(&tx, deck_id, revision, ticket)?;
        if value.deck.status != "generating" {
            return Err(invalid("Generation was retired"));
        }
        let message: String = message.chars().take(1000).collect();
        tx.execute(
            "UPDATE quiz_decks SET status='failed',error=?1 WHERE id=?2",
            params![message, deck_id],
        )?;
        ticket.check()?;
        tx.commit()?;
        self.quiz_generations
            .lock()
            .map_err(|_| Error::Revoked)?
            .remove(&deck_id);
        ticket.check()
    }
    pub fn quiz_retry(
        &mut self,
        deck_id: i64,
        revision: &str,
        ticket: &Ticket,
    ) -> Result<DeckView> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let value = expected(&tx, deck_id, revision, ticket)?;
        if value.deck.status != "failed" {
            return Err(invalid("Only a failed quiz can be retried"));
        }
        tx.execute("DELETE FROM quiz_questions WHERE deck_id=?1", [deck_id])?;
        tx.execute("DELETE FROM quiz_attempts WHERE deck_id=?1", [deck_id])?;
        tx.execute(
            "UPDATE quiz_decks SET status='generating',error=NULL,question_count=0 WHERE id=?1",
            [deck_id],
        )?;
        let result = view(&tx, deck_id, ticket)?;
        ticket.check()?;
        tx.commit()?;
        self.quiz_generations
            .lock()
            .map_err(|_| Error::Revoked)?
            .remove(&deck_id);
        ticket.check()?;
        Ok(result)
    }
    pub fn quiz_delete(&mut self, deck_id: i64, revision: &str, ticket: &Ticket) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        expected(&tx, deck_id, revision, ticket)?;
        tx.execute("DELETE FROM quiz_decks WHERE id=?1", [deck_id])?;
        ticket.check()?;
        tx.commit()?;
        self.quiz_generations
            .lock()
            .map_err(|_| Error::Revoked)?
            .remove(&deck_id);
        ticket.check()
    }
    pub fn quiz_start_attempt(
        &mut self,
        deck_id: i64,
        revision: &str,
        ticket: &Ticket,
    ) -> Result<StartedAttempt> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let data = expected(&tx, deck_id, revision, ticket)?;
        playable(&data)?;
        // A fresh run supersedes only blank, unfinished placeholders. Retain
        // imported drafts and every scored receipt, including historical ones.
        tx.execute(
            "DELETE FROM quiz_attempts WHERE deck_id=?1 AND finished_at IS NULL AND score IS NULL AND answers='[]'",
            [deck_id],
        )?;
        tx.execute("INSERT INTO quiz_attempts(deck_id) VALUES(?1)", [deck_id])?;
        let result = StartedAttempt {
            attempt: read_attempt(&tx, tx.last_insert_rowid())?,
            data,
        };
        ticket.check()?;
        tx.commit()?;
        ticket.check()?;
        Ok(result)
    }
    pub fn quiz_finish_attempt(
        &mut self,
        deck_id: i64,
        attempt_id: i64,
        revision: &str,
        answers: &[quiz::SubmittedAnswer],
        ticket: &Ticket,
    ) -> Result<Attempt> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let data = expected(&tx, deck_id, revision, ticket)?;
        playable(&data)?;
        let old = read_attempt(&tx, attempt_id)?;
        if old.deck_id != deck_id {
            return Err(invalid("Attempt belongs to another quiz"));
        }
        let questions = data
            .questions
            .iter()
            .map(|q| quiz::ScorableQuestion {
                id: q.id,
                correct_index: q.correct_index,
            })
            .collect::<Vec<_>>();
        let scored =
            quiz::score_answers(&questions, answers).map_err(|e| invalid(&e.to_string()))?;
        let value = serde_json::to_value(&scored.scored)?;
        if old.finished_at.is_some() {
            if old.answers != value || old.score != Some(scored.score as i64) {
                return Err(invalid("Attempt already finished with different answers"));
            }
            ticket.check()?;
            tx.commit()?;
            ticket.check()?;
            return Ok(old);
        }
        tx.execute("UPDATE quiz_attempts SET finished_at=unixepoch(),answers=?1,score=?2 WHERE id=?3 AND finished_at IS NULL",params![serde_json::to_string(&value)?,scored.score,attempt_id])?;
        let result = read_attempt(&tx, attempt_id)?;
        ticket.check()?;
        tx.commit()?;
        ticket.check()?;
        Ok(result)
    }
    /// Only call while opening an exclusive workspace, before admitting jobs.
    pub fn quiz_reconcile_interrupted(&mut self, ticket: &Ticket) -> Result<usize> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        ticket.check()?;
        let count=tx.execute("UPDATE quiz_decks SET status='failed',error='Generation was interrupted (app closed or locked). Retry to regenerate.' WHERE status='generating'",[])?;
        tx.execute(
            "DELETE FROM quiz_attempts WHERE finished_at IS NULL AND score IS NULL AND answers='[]'",
            [],
        )?;
        ticket.check()?;
        tx.commit()?;
        self.quiz_generations
            .lock()
            .map_err(|_| Error::Revoked)?
            .clear();
        ticket.check()?;
        Ok(count)
    }
}
