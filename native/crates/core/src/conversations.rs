//! Original workspace conversation/message/citation schema. Mutations stay in
//! the selected encrypted store; assistant text and its citations commit together.
use crate::{
    Error, Result,
    answer_pipeline::{self, Step},
    citation_markers::{CitationMatch, find_citation_matches},
    qa::{HistoryMessage, Role},
    session::Ticket,
    store::{SourceHit, Store},
};
use rusqlite::{Row, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashSet;

/// Electron chatTurn.ts reconciles sources independently of completion.
/// With no prose markers these are provided context only. A marker must
/// match both supplied IDs to authorize an inline link or a cited label.
pub fn chat_sources<'a>(content: &str, offered: &'a [SourceHit]) -> Vec<&'a SourceHit> {
    crate::citation_markers::reconcile_citations(
        content, &offered.iter().collect::<Vec<_>>(),
        |h| format!("{}-{}", h.document_id, h.chunk_id),
    )
}

pub fn chat_citations(content: &str, offered: &[SourceHit]) -> Vec<CitationMatch> {
    find_citation_matches(content).into_iter().filter(|c| {
        offered.iter().any(|h| h.chunk_id as u64 == c.marker.chunk_id
            && h.document_id as u64 == c.marker.document_id)
    }).collect()
}

const PAGE_SIZE: usize = 50;

// Older imported databases can lack these nullable Electron columns. Keep
// their original schema and conversation behavior without inventing timings.
fn has_metrics(db: &rusqlite::Connection) -> Result<bool> {
    Ok(db.query_row(
        "SELECT COUNT(*)=3 FROM pragma_table_info('messages') WHERE name IN ('ttft_ms','tokens_per_sec','token_count')",
        [],
        |row| row.get(0),
    )?)
}

#[derive(Debug, Serialize)]
pub struct Conversation {
    pub id: i64,
    pub title: Option<String>,
    pub active_document_ids: Vec<i64>,
    pub created_at: i64,
    pub last_activity_at: i64,
    pub message_count: usize,
}
#[derive(Debug, Serialize)]
pub struct ConversationList {
    pub items: Vec<Conversation>,
    pub offset: usize,
    pub total: usize,
    pub page_size: usize,
}
#[derive(Debug, Serialize)]
pub struct Message {
    pub id: i64,
    pub role: String,
    pub content: String,
    pub created_at: i64,
    pub metrics: Option<ChatMetrics>,
    pub citations: Vec<CitationMatch>,
    pub hits: Vec<SourceHit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pipeline: Vec<Step>,
}

fn has_pipeline(db: &rusqlite::Connection) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('messages') WHERE name='pipeline')",
        [],
        |r| r.get(0),
    )?)
}
#[derive(Debug, Serialize)]
pub struct ConversationPage {
    pub conversation: Conversation,
    pub messages: Vec<Message>,
    pub has_older: bool,
    pub is_latest: bool,
    /// Whole stored message snapshot, not just the visible 50-message page.
    /// None for older pages or histories outside the regeneration read budget.
    pub revision: Option<String>,
}

const REVISION_BYTES: i64 = 16 * 1024 * 1024;
const REVISION_MESSAGES: i64 = 16_384;
const JS_SAFE_ID: i64 = 9_007_199_254_740_991;

fn message_revision(
    db: &rusqlite::Connection,
    conversation: i64,
    ticket: &Ticket,
) -> Result<Option<String>> {
    ticket.check()?;
    let (count, bytes): (i64, i64) = db.query_row(
        "SELECT COUNT(*),COALESCE(SUM(length(CAST(content AS BLOB))),0) FROM (SELECT content FROM messages WHERE conversation_id=?1 LIMIT ?2)",
        params![conversation, REVISION_MESSAGES + 1], |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if count > REVISION_MESSAGES || bytes > REVISION_BYTES {
        return Ok(None);
    }
    let mut digest = Sha256::new();
    digest.update(b"loklm-conversation-messages-v1\0");
    digest.update(conversation.to_le_bytes());
    digest.update(count.to_le_bytes());
    let mut statement =
        db.prepare("SELECT id,role,content FROM messages WHERE conversation_id=?1 ORDER BY id")?;
    let mut rows = statement.query([conversation])?;
    while let Some(row) = rows.next()? {
        ticket.check()?;
        let id: i64 = row.get(0)?;
        let role: String = row.get(1)?;
        let content: String = row.get(2)?;
        digest.update(id.to_le_bytes());
        for value in [role, content] {
            digest.update((value.len() as u64).to_le_bytes());
            digest.update(value.as_bytes());
        }
    }
    ticket.check()?;
    Ok(Some(hex::encode(digest.finalize())))
}

fn conversation(r: &Row<'_>) -> rusqlite::Result<Conversation> {
    let active: String = r.get(2)?;
    let active_document_ids = serde_json::from_str(&active).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(Conversation {
        id: r.get(0)?,
        title: r.get(1)?,
        active_document_ids,
        created_at: r.get(3)?,
        last_activity_at: r.get(4)?,
        message_count: r.get(5)?,
    })
}
fn title(value: &str) -> Result<Option<&str>> {
    if value.len() > 1000 {
        return Err(Error::Invalid("Conversation title is too long".into()));
    }
    Ok((!value.trim().is_empty()).then_some(value.trim()))
}

impl Store {
    pub fn conversations(&self, offset: usize, ticket: &Ticket) -> Result<ConversationList> {
        ticket.check()?;
        let total: usize = self
            .db
            .query_row("SELECT count(*) FROM conversations", [], |r| r.get(0))?;
        if offset > total {
            return Err(Error::Invalid("Conversation page is out of range".into()));
        }
        let mut st = self.db.prepare("SELECT c.id,c.title,c.active_document_ids,c.created_at,COALESCE(MAX(m.created_at),c.created_at),COUNT(m.id) FROM conversations c LEFT JOIN messages m ON m.conversation_id=c.id GROUP BY c.id ORDER BY 5 DESC,c.id DESC LIMIT ?1 OFFSET ?2")?;
        let items = st
            .query_map(params![PAGE_SIZE as i64, offset as i64], conversation)?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        ticket.check()?;
        Ok(ConversationList {
            items,
            offset,
            total,
            page_size: PAGE_SIZE,
        })
    }
    pub fn create_conversation(&mut self, name: &str, ticket: &Ticket) -> Result<i64> {
        ticket.check()?;
        let name = title(name)?;
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO conversations(title,active_document_ids) VALUES(?1,'[]')",
            [name],
        )?;
        let id = tx.last_insert_rowid();
        ticket.check()?;
        tx.commit()?;
        ticket.check()?;
        Ok(id)
    }
    pub fn rename_conversation(&mut self, id: i64, name: &str, ticket: &Ticket) -> Result<()> {
        ticket.check()?;
        let name = title(name)?;
        let tx = self.db.transaction()?;
        if tx.execute(
            "UPDATE conversations SET title=?1 WHERE id=?2",
            params![name, id],
        )? != 1
        {
            return Err(Error::Invalid("Conversation no longer exists".into()));
        }
        ticket.check()?;
        tx.commit()?;
        ticket.check()
    }
    pub fn remove_conversation(&mut self, id: i64, ticket: &Ticket) -> Result<()> {
        ticket.check()?;
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM conversations WHERE id=?1", [id])?;
        ticket.check()?;
        tx.commit()?;
        ticket.check()
    }
    pub fn set_conversation_documents(
        &mut self,
        id: i64,
        documents: &[i64],
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        if documents.len() > 4096 || documents.iter().any(|id| !(1..=JS_SAFE_ID).contains(id)) {
            return Err(Error::Invalid("Invalid conversation document selection".into()));
        }
        let mut seen = HashSet::new();
        let documents: Vec<_> = documents.iter().copied().filter(|id| seen.insert(*id)).collect();
        let encoded = serde_json::to_string(&documents)?;
        let tx = self.db.transaction()?;
        let count: usize = tx.query_row(
            "SELECT count(*) FROM documents WHERE id IN (SELECT value FROM json_each(?1))",
            [&encoded], |row| row.get(0),
        )?;
        if count != documents.len() {
            return Err(Error::Invalid("A selected document is no longer in this workspace".into()));
        }
        if tx.execute("UPDATE conversations SET active_document_ids=?1 WHERE id=?2", params![encoded,id])? != 1 {
            return Err(Error::Invalid("Conversation no longer exists".into()));
        }
        ticket.check()?;
        tx.commit()?;
        ticket.check()
    }
    /// Original deleteLatestTurn contract: unchanged adjacent final user and
    /// assistant only, with both cascading deletes in one transaction. The
    /// revision carries the original UI's whole-history comparison across our
    /// bounded history pages. Workspace authorization belongs to the caller
    /// selecting this encrypted Store; IDs are never resolved in another Store.
    pub fn delete_latest_turn(
        &mut self,
        conversation: i64,
        user_message: i64,
        assistant_message: i64,
        expected_revision: &str,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        if [conversation, user_message, assistant_message]
            .iter()
            .any(|id| !(1..=JS_SAFE_ID).contains(id))
            || user_message == assistant_message
            || expected_revision.len() != 64
            || !expected_revision.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(Error::Invalid("Invalid conversation turn".into()));
        }
        let tx = self.db.transaction()?;
        let revision = message_revision(&tx, conversation, ticket)?;
        if revision.as_deref() != Some(expected_revision) {
            return Err(Error::Invalid(
                "Conversation changed; reload it before regenerating".into(),
            ));
        }
        let latest = {
            let mut statement = tx.prepare(
                "SELECT id,role FROM messages WHERE conversation_id=?1 ORDER BY id DESC LIMIT 2",
            )?;
            statement
                .query_map([conversation], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                })?
                .collect::<std::result::Result<Vec<_>, _>>()?
        };
        if latest
            != [
                (assistant_message, "assistant".to_string()),
                (user_message, "user".to_string()),
            ]
        {
            return Err(Error::Invalid(
                "Conversation changed; reload it before regenerating".into(),
            ));
        }
        ticket.check()?;
        tx.execute("DELETE FROM messages WHERE id=?1", [assistant_message])?;
        tx.execute("DELETE FROM messages WHERE id=?1", [user_message])?;
        ticket.check()?;
        tx.commit()?;
        ticket.check()
    }
    pub fn conversation_page(
        &self,
        id: i64,
        before: Option<i64>,
        ticket: &Ticket,
    ) -> Result<ConversationPage> {
        ticket.check()?;
        if before.is_some_and(|n| n < 1) {
            return Err(Error::Invalid("Invalid message cursor".into()));
        }
        // Rows, citation authorization and the whole-history revision must
        // describe one SQLite snapshot, including against another connection.
        let read = self.db.unchecked_transaction()?;
        let conversation = self.db.query_row("SELECT c.id,c.title,c.active_document_ids,c.created_at,COALESCE(MAX(m.created_at),c.created_at),COUNT(m.id) FROM conversations c LEFT JOIN messages m ON m.conversation_id=c.id WHERE c.id=?1 GROUP BY c.id", [id], conversation)?;
        let bytes: i64 = self.db.query_row("SELECT COALESCE(SUM(length(CAST(content AS BLOB))),0) FROM (SELECT content FROM messages WHERE conversation_id=?1 AND (?2 IS NULL OR id<?2) ORDER BY id DESC LIMIT ?3)", params![id,before,PAGE_SIZE as i64], |r| r.get(0))?;
        if bytes > 4 * 1024 * 1024 {
            return Err(Error::Unsupported(
                "Conversation page exceeds the 4 MiB reader budget".into(),
            ));
        }
        let columns = if has_metrics(&self.db)? {
            "ttft_ms,tokens_per_sec,token_count"
        } else {
            "NULL,NULL,NULL"
        };
        // Bound optional metadata before materializing it. A legacy schema or
        // a malformed pipeline must not prevent reading a valid answer.
        let pipeline = if has_pipeline(&read)? {
            "CASE WHEN role='assistant' AND typeof(pipeline)='text' AND length(CAST(pipeline AS BLOB))<=16384 THEN pipeline END"
        } else {
            "NULL"
        };
        let mut st = self.db.prepare(&format!("SELECT id,role,content,created_at,{columns},{pipeline} FROM messages WHERE conversation_id=?1 AND (?2 IS NULL OR id<?2) ORDER BY id DESC LIMIT ?3"))?;
        let mut messages = st
            .query_map(params![id, before, PAGE_SIZE as i64], |r| {
                Ok(Message {
                    id: r.get(0)?,
                    role: r.get(1)?,
                    content: r.get(2)?,
                    created_at: r.get(3)?,
                    metrics: r.get::<_, Option<i64>>(4).ok().flatten().filter(|ms| *ms >= 0).map(|ttft_ms| ChatMetrics {
                        ttft_ms,
                        tokens_per_sec: r.get::<_, Option<f64>>(5).ok().flatten().filter(|v| v.is_finite() && *v > 0.0),
                        token_count: r.get::<_, Option<i64>>(6).ok().flatten().filter(|v| *v > 0),
                    }),
                    citations: vec![],
                    hits: vec![],
                    pipeline: r.get::<_, String>(7).ok().as_deref().map(answer_pipeline::decode).unwrap_or_default(),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        messages.reverse();
        for message in &mut messages {
            ticket.check()?;
            // Only still-persisted citation rows authorize links. A document
            // removal cascades them; re-scanning history must not recreate them.
            let mut st = self.db.prepare("SELECT cit.chunk_id FROM citations cit JOIN chunks c ON c.id=cit.chunk_id WHERE cit.message_id=?1 GROUP BY cit.chunk_id ORDER BY MIN(cit.id)")?;
            let ids = st
                .query_map([message.id], |r| r.get::<_, i64>(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            if ids.len() > 256 || message.content.len() > 1024 * 1024 {
                return Err(Error::Unsupported(
                    "Stored message exceeds the bounded native reader".into(),
                ));
            }
            message.hits = ids
                .into_iter()
                .map(|chunk| self.source(chunk, ticket))
                .collect::<Result<_>>()?;
            if message.role == "assistant" {
                message.citations = chat_citations(&message.content, &message.hits);
            }
        }
        let has_older = if let Some(first) = messages.first() {
            self.db.query_row(
                "SELECT EXISTS(SELECT 1 FROM messages WHERE conversation_id=?1 AND id<?2)",
                params![id, first.id],
                |r| r.get(0),
            )?
        } else {
            false
        };
        ticket.check()?;
        let page = ConversationPage {
            conversation,
            messages,
            has_older,
            is_latest: before.is_none(),
            revision: if before.is_none() {
                message_revision(&self.db, id, ticket)?
            } else {
                None
            },
        };
        read.commit()?;
        ticket.check()?;
        Ok(page)
    }
    /// The desktop's 8192-token context reserves at most 1024 estimated history
    /// tokens. 512 framed messages exceed that budget even with empty bodies;
    /// the original pack_history_to_budget performs the final selection.
    pub fn conversation_history(&self, id: i64, ticket: &Ticket) -> Result<Vec<HistoryMessage>> {
        self.history_before(id, None, ticket)
    }

    fn history_before(&self, id: i64, before: Option<i64>, ticket: &Ticket) -> Result<Vec<HistoryMessage>> {
        ticket.check()?;
        self.db
            .query_row("SELECT id FROM conversations WHERE id=?1", [id], |r| {
                r.get::<_, i64>(0)
            })?;
        let bytes: i64 = self.db.query_row("SELECT COALESCE(SUM(length(CAST(content AS BLOB))),0) FROM (SELECT content FROM messages WHERE conversation_id=?1 AND (?2 IS NULL OR id<?2) AND role IN ('user','assistant') ORDER BY id DESC LIMIT 512)", params![id, before], |r| r.get(0))?;
        if bytes > 16 * 1024 * 1024 {
            return Err(Error::Unsupported(
                "Conversation history exceeds the 16 MiB input budget".into(),
            ));
        }
        let mut st = self.db.prepare("SELECT role,content FROM messages WHERE conversation_id=?1 AND (?2 IS NULL OR id<?2) AND role IN ('user','assistant') ORDER BY id DESC LIMIT 512")?;
        let mut history = st
            .query_map(params![id, before], |r| {
                let role: String = r.get(0)?;
                Ok(HistoryMessage {
                    role: if role == "user" {
                        Role::User
                    } else {
                        Role::Assistant
                    },
                    content: r.get(1)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        history.reverse();
        ticket.check()?;
        Ok(history)
    }
    pub fn append_user_message(
        &mut self,
        conversation: i64,
        content: &str,
        ticket: &Ticket,
    ) -> Result<i64> {
        if content.trim().is_empty() || content.len() > 4096 {
            return Err(Error::Invalid("Question must contain 1–4096 bytes".into()));
        }
        let id = self.append_message(conversation, "user", content, &[], None, None, &[], ticket)?;
        ticket.check()?;
        Ok(id)
    }
    pub fn append_assistant_message(
        &mut self,
        conversation: i64,
        content: &str,
        sources: &[SourceHit],
        ticket: &Ticket,
    ) -> Result<i64> {
        self.append_assistant_with_pipeline(conversation, content, sources, &[], ticket)
    }
    pub fn append_assistant_with_pipeline(
        &mut self,
        conversation: i64,
        content: &str,
        sources: &[SourceHit],
        pipeline: &[Step],
        ticket: &Ticket,
    ) -> Result<i64> {
        if content.trim().is_empty() || content.len() > 128 * 1024 || sources.len() > 256 {
            return Err(Error::Invalid("Invalid assistant message budget".into()));
        }
        let id = self.append_message(conversation, "assistant", content, sources, None, None, pipeline, ticket)?;
        ticket.check()?;
        Ok(id)
    }
    #[allow(clippy::too_many_arguments)]
    fn append_message(
        &mut self,
        conversation: i64,
        role: &str,
        content: &str,
        sources: &[SourceHit],
        metrics: Option<ChatMetrics>,
        replace: Option<i64>,
        pipeline: &[Step],
        ticket: &Ticket,
    ) -> Result<i64> {
        ticket.check()?;
        let sources = chat_sources(content, sources);
        let tx = self.db.transaction()?;
        if let Some(old) = replace
            && tx.execute(
                "DELETE FROM messages WHERE id=?1 AND conversation_id=?2 AND role='assistant' AND id=(SELECT MAX(id) FROM messages WHERE conversation_id=?2)",
                params![old, conversation],
            )? != 1
        {
            return Err(Error::Invalid("Interrupted answer changed".into()));
        }
        if let Some(metrics) = metrics && has_metrics(&tx)? {
            tx.execute(
                "INSERT INTO messages(conversation_id,role,content,ttft_ms,tokens_per_sec,token_count) VALUES(?1,?2,?3,?4,?5,?6)",
                params![conversation, role, content, metrics.ttft_ms, metrics.tokens_per_sec, metrics.token_count],
            )?;
        } else {
            tx.execute(
                "INSERT INTO messages(conversation_id,role,content) VALUES(?1,?2,?3)",
                params![conversation, role, content],
            )?;
        }
        let id = tx.last_insert_rowid();
        if !pipeline.is_empty() {
            if !has_pipeline(&tx)? {
                tx.execute_batch("ALTER TABLE messages ADD COLUMN pipeline TEXT")?;
            }
            tx.execute("UPDATE messages SET pipeline=?1 WHERE id=?2",
                params![serde_json::to_string(pipeline)?, id])?;
        }
        for source in sources {
            ticket.check()?;
            let document: i64 = tx.query_row(
                "SELECT document_id FROM chunks WHERE id=?1",
                [source.chunk_id],
                |r| r.get(0),
            )?;
            if document != source.document_id || !source.score.is_finite() {
                return Err(Error::Invalid("Assistant citation source changed".into()));
            }
            tx.execute(
                "INSERT INTO citations(message_id,chunk_id,score) VALUES(?1,?2,?3)",
                params![id, source.chunk_id, source.score],
            )?;
        }
        ticket.check()?;
        tx.commit()?;
        // Record the committed identity before the caller checks for late Stop.
        Ok(id)
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct ChatMetrics {
    pub ttft_ms: i64,
    pub token_count: Option<i64>,
    pub tokens_per_sec: Option<f64>,
}

#[derive(Default)]
pub struct ChatClock {
    first: Option<std::time::Duration>,
}

impl ChatClock {
    pub fn emitted(&mut self, elapsed: std::time::Duration, text: &str) {
        if !text.is_empty() {
            self.first.get_or_insert(elapsed);
        }
    }

    pub fn finish(&self, elapsed: std::time::Duration, tokens: Option<usize>) -> Option<ChatMetrics> {
        let first = self.first?;
        let seconds = elapsed.saturating_sub(first).as_secs_f64();
        let token_count = tokens.filter(|n| *n > 0).and_then(|n| i64::try_from(n).ok());
        Some(ChatMetrics {
            ttft_ms: (first.as_secs_f64() * 1000.0).round() as i64,
            token_count,
            tokens_per_sec: token_count.filter(|n| *n > 1 && seconds > 0.0)
                .map(|n| n as f64 / seconds),
        })
    }
}

/// One receipt per conversation for this unlocked session. Never infer a
/// retry from matching text. A new request may intentionally repeat it.
#[derive(Default)]
pub struct ChatAttempts {
    latest: std::collections::HashMap<(u64, i64), Receipt>,
}

#[derive(Clone, Copy)]
struct Receipt {
    request: Option<u64>,
    user: i64,
    assistant: Option<i64>,
    completed: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SavedRequest {
    pub id: u64,
    pub completed: bool,
}

impl ChatAttempts {
    /// Only confirm a request when its exact rows are visible at the tail.
    /// Stop can race either commit, leaving just the question or a full pair.
    pub fn saved_request(&self, workspace: u64, page: &ConversationPage) -> Option<SavedRequest> {
        if !page.is_latest {
            return None;
        }
        let receipt = self.latest.get(&(workspace, page.conversation.id))?;
        let mut rows = page.messages.iter().rev();
        if let Some(id) = receipt.assistant
            && !rows.next().is_some_and(|m| m.id == id && m.role == "assistant")
        {
            return None;
        }
        let user = rows.next()?;
        if user.id != receipt.user || user.role != "user" {
            return None;
        }
        Some(SavedRequest { id: receipt.request?, completed: receipt.completed })
    }

    /// Only the interrupted tail of the current session can be retried in place.
    pub fn interrupted_request(&self, workspace: u64, conversation: i64, user: i64, assistant: i64) -> Option<u64> {
        let receipt = self.latest.get(&(workspace, conversation))?;
        if receipt.completed || receipt.user != user || receipt.assistant != Some(assistant) {
            return None;
        }
        receipt.request
    }

    pub fn forget_workspace(&mut self, workspace: u64) {
        self.latest.retain(|(id, _), _| *id != workspace);
    }

    pub fn forget(&mut self, workspace: u64, conversation: i64) {
        self.latest.remove(&(workspace, conversation));
    }

    /// None means completion won a race with Stop or a lost IPC reply.
    /// The caller can return the durable page without generating again.
    pub fn begin(
        &mut self,
        store: &mut Store,
        workspace: u64,
        page: &ConversationPage,
        request: Option<u64>,
        query: &str,
        ticket: &Ticket,
    ) -> Result<Option<Vec<HistoryMessage>>> {
        ticket.check()?;
        if query.trim().is_empty() || query.len() > 4096 || !page.is_latest {
            return Err(Error::Invalid("Invalid question or stale page".into()));
        }
        let conversation = page.conversation.id;
        let key = (workspace, conversation);
        if let Some(previous) = self.latest.get(&key)
            && request.is_some() && previous.request == request
        {
            let mut rows = page.messages.iter().rev();
            if let Some(id) = previous.assistant
                && !rows.next().is_some_and(|m| m.id == id && m.role == "assistant")
            {
                return Err(Error::Invalid("The saved answer changed. Reload the chat.".into()));
            }
            if !rows.next().is_some_and(|m| {
                m.id == previous.user && m.role == "user" && m.content == query
            }) {
                return Err(Error::Invalid("The saved question changed. Reload the chat.".into()));
            }
            if previous.completed {
                return Ok(None);
            }
            return store.history_before(conversation, Some(previous.user), ticket).map(Some);
        }
        let history = store.conversation_history(conversation, ticket)?;
        let user = store.append_message(conversation, "user", query, &[], None, None, &[], ticket)?;
        self.latest.insert(key, Receipt { request, user, assistant: None, completed: false });
        ticket.check()?;
        Ok(Some(history))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn finish(
        &mut self,
        store: &mut Store,
        workspace: u64,
        conversation: i64,
        content: &str,
        sources: &[SourceHit],
        metrics: Option<ChatMetrics>,
        completed: bool,
        ticket: &Ticket,
    ) -> Result<()> {
        self.finish_with_pipeline(store, workspace, conversation, content, sources, metrics, &[], completed, ticket)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn finish_with_pipeline(
        &mut self,
        store: &mut Store,
        workspace: u64,
        conversation: i64,
        content: &str,
        sources: &[SourceHit],
        metrics: Option<ChatMetrics>,
        pipeline: &[Step],
        completed: bool,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        let receipt = self.latest.get_mut(&(workspace, conversation)).ok_or(Error::Revoked)?;
        if receipt.completed || content.trim().is_empty() || content.len() > 128 * 1024 || sources.len() > 256 {
            return Err(Error::Invalid("Invalid assistant message".into()));
        }
        // Keep the first interrupted answer visible through subsequent failed
        // attempts. Only a successful retry replaces it, in one transaction.
        if !completed && receipt.assistant.is_some() {
            return Ok(());
        }
        let id = store.append_message(conversation, "assistant", content, sources, metrics, receipt.assistant, pipeline, ticket)?;
        receipt.assistant = Some(id);
        receipt.completed = completed;
        ticket.check()
    }
}
