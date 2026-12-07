//! Original workspace conversation/message/citation schema. Mutations stay in
//! the selected encrypted store; assistant text and its citations commit together.
use crate::{
    Error, Result,
    citation_markers::{CitationMatch, find_citation_matches},
    qa::{HistoryMessage, Role},
    session::Ticket,
    store::{SourceHit, Store},
};
use rusqlite::{Row, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashSet;

const PAGE_SIZE: usize = 50;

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
    pub citations: Vec<CitationMatch>,
    pub hits: Vec<SourceHit>,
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
        let mut st = self.db.prepare("SELECT id,role,content,created_at FROM messages WHERE conversation_id=?1 AND (?2 IS NULL OR id<?2) ORDER BY id DESC LIMIT ?3")?;
        let mut messages = st
            .query_map(params![id, before, PAGE_SIZE as i64], |r| {
                Ok(Message {
                    id: r.get(0)?,
                    role: r.get(1)?,
                    content: r.get(2)?,
                    created_at: r.get(3)?,
                    citations: vec![],
                    hits: vec![],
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
                message.citations = find_citation_matches(&message.content)
                    .into_iter()
                    .filter(|c| {
                        message.hits.iter().any(|h| {
                            h.chunk_id as u64 == c.marker.chunk_id
                                && h.document_id as u64 == c.marker.document_id
                        })
                    })
                    .collect();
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
        ticket.check()?;
        self.db
            .query_row("SELECT id FROM conversations WHERE id=?1", [id], |r| {
                r.get::<_, i64>(0)
            })?;
        let bytes: i64 = self.db.query_row("SELECT COALESCE(SUM(length(CAST(content AS BLOB))),0) FROM (SELECT content FROM messages WHERE conversation_id=?1 AND role IN ('user','assistant') ORDER BY id DESC LIMIT 512)", [id], |r| r.get(0))?;
        if bytes > 16 * 1024 * 1024 {
            return Err(Error::Unsupported(
                "Conversation history exceeds the 16 MiB input budget".into(),
            ));
        }
        let mut st = self.db.prepare("SELECT role,content FROM messages WHERE conversation_id=?1 AND role IN ('user','assistant') ORDER BY id DESC LIMIT 512")?;
        let mut history = st
            .query_map([id], |r| {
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
        self.append_message(conversation, "user", content, &[], ticket)
    }
    pub fn append_assistant_message(
        &mut self,
        conversation: i64,
        content: &str,
        sources: &[SourceHit],
        ticket: &Ticket,
    ) -> Result<i64> {
        if content.trim().is_empty() || content.len() > 128 * 1024 || sources.len() > 256 {
            return Err(Error::Invalid("Invalid assistant message budget".into()));
        }
        self.append_message(conversation, "assistant", content, sources, ticket)
    }
    fn append_message(
        &mut self,
        conversation: i64,
        role: &str,
        content: &str,
        sources: &[SourceHit],
        ticket: &Ticket,
    ) -> Result<i64> {
        ticket.check()?;
        let visible = find_citation_matches(content)
            .into_iter()
            .map(|m| (m.marker.document_id, m.marker.chunk_id))
            .collect::<HashSet<_>>();
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO messages(conversation_id,role,content) VALUES(?1,?2,?3)",
            params![conversation, role, content],
        )?;
        let id = tx.last_insert_rowid();
        let mut seen = HashSet::new();
        for source in sources {
            ticket.check()?;
            if !visible.contains(&(source.document_id as u64, source.chunk_id as u64))
                || !seen.insert(source.chunk_id)
            {
                continue;
            }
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
        ticket.check()?;
        Ok(id)
    }
}
