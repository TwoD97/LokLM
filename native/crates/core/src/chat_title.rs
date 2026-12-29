//! Bundled LlamaService.generateTitle from Electron v0.7.4.
use crate::{Result, conversations::ConversationPage, qa::Language, session::Ticket, store::Store};
use rusqlite::params;
use zeroize::Zeroizing;

pub const SYSTEM: &str = "Write only a short conversation title in the requested language.";
pub const MAX_TOKENS: usize = 48;

/// One offer per committed answer. Claiming it consumes the offer even if the
/// model has since been parked or generation fails. Foreground work preempts it.
#[derive(Default)]
pub struct TitleRequests {
    ready: Option<(u64, i64, u64, Language)>,
    running: Option<Ticket>,
}

impl TitleRequests {
    pub fn retire(&mut self) {
        self.ready = None;
        if let Some(ticket) = self.running.take() {
            ticket.cancel();
        }
    }

    pub fn offer(&mut self, workspace: u64, conversation: i64, request: u64, language: Language) {
        self.retire();
        self.ready = Some((workspace, conversation, request, language));
    }

    pub fn claim(
        &mut self,
        workspace: u64,
        conversation: i64,
        request: u64,
        ticket: &Ticket,
    ) -> Option<Language> {
        ticket.check().ok()?;
        let (w, c, id, language) = self.ready?;
        if (w, c, id) != (workspace, conversation, request) {
            return None;
        }
        self.ready = None;
        self.running = Some(ticket.clone());
        Some(language)
    }
}

pub fn first_send(new_chat: Option<(u64, i64)>, workspace: u64, conversation: Option<i64>) -> bool {
    conversation.is_none_or(|id| new_chat == Some((workspace, id)))
}

/// Called only after both messages commit. Native New chat allocates a row
/// before Send, whereas the shipping renderer creates it during Send.
pub fn should_offer(before: &ConversationPage, fresh_send: bool, refused: bool) -> bool {
    fresh_send
        && !refused
        && before.is_latest
        && before.conversation.message_count == 0
        && before
            .conversation
            .title
            .as_deref()
            .is_none_or(|s| s.trim_matches(space).is_empty())
}

fn space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

fn prefix(text: &str, units: usize) -> &str {
    let mut remaining = units;
    for (index, ch) in text.char_indices() {
        if ch.len_utf16() > remaining {
            return &text[..index];
        }
        remaining -= ch.len_utf16();
    }
    text
}

fn excerpt(text: &str) -> String {
    let head = prefix(text, 1200);
    if head.len() == text.len() {
        text.to_owned()
    } else {
        format!("{}…", head.trim_matches(space))
    }
}

fn clean(raw: &str) -> Option<String> {
    let mut line = raw
        .split('\n')
        .map(|s| s.trim_matches(space))
        .find(|s| !s.is_empty())?;
    if let Some(label) = line.get(..5)
        && (label.eq_ignore_ascii_case("title") || label.eq_ignore_ascii_case("titel"))
        && let Some(rest) = line[5..]
            .trim_start_matches(space)
            .strip_prefix([':', '-', '–', '—'])
    {
        line = rest.trim_start_matches(space);
    }
    let text = line
        .trim_matches(['"', '\'', '“', '”', '„', '‘', '’', '«', '»'])
        .trim_end_matches(|c| space(c) || ".。!?！？".contains(c))
        .trim_matches(space);
    if text.is_empty() {
        return None;
    }
    Some(if text.encode_utf16().count() > 64 {
        format!("{}…", prefix(text, 63).trim_end_matches(space))
    } else {
        text.to_owned()
    })
}

pub struct FirstTurn {
    conversation: i64,
    user: i64,
    assistant: i64,
    prompt: Zeroizing<String>,
}

impl FirstTurn {
    pub fn from_page(page: &ConversationPage, language: Language) -> Option<Self> {
        let [user, assistant] = page.messages.as_slice() else {
            return None;
        };
        if !page.is_latest
            || page.conversation.message_count != 2
            || page
                .conversation
                .title
                .as_deref()
                .is_some_and(|s| !s.trim_matches(space).is_empty())
            || user.role != "user"
            || assistant.role != "assistant"
        {
            return None;
        }
        let lang = match language {
            Language::De => "Deutsch",
            Language::En => "English",
        };
        let prompt = format!(
            "Erstelle einen kurzen, prägnanten Titel (3 bis 6 Wörter) für dieses Gespräch in {lang}.\n\
             Antworte nur mit dem Titel selbst — keine Anführungszeichen, kein Punkt am Ende, keine Einleitung.\n\n\
             Benutzer: {}\n\nAssistent: {}\n\nTitel:",
            excerpt(&user.content),
            excerpt(&assistant.content)
        );
        Some(Self {
            conversation: page.conversation.id,
            user: user.id,
            assistant: assistant.id,
            prompt: Zeroizing::new(prompt),
        })
    }

    pub fn generate(
        &self,
        ticket: &Ticket,
        generate: impl FnOnce(&str, &str, usize, &Ticket) -> Result<String>,
    ) -> Option<String> {
        ticket.check().ok()?;
        let raw = Zeroizing::new(generate(SYSTEM, &self.prompt, MAX_TOKENS, ticket).ok()?);
        ticket.check().ok()?;
        clean(&raw)
    }

    /// The user may have renamed or deleted the chat, or regenerated this pair,
    /// while the model was running. Later messages alone leave the pair valid.
    pub fn save(&self, store: &mut Store, title: &str, ticket: &Ticket) -> Result<bool> {
        ticket.check()?;
        let tx = store.db.transaction()?;
        let changed = tx.execute(
            "UPDATE conversations SET title=?1 WHERE id=?2 AND (title IS NULL OR trim(title)='')
             AND EXISTS (SELECT 1 FROM messages WHERE conversation_id=?2 AND id=?3 AND role='user')
             AND EXISTS (SELECT 1 FROM messages WHERE conversation_id=?2 AND id=?4 AND role='assistant')",
            params![title, self.conversation, self.user, self.assistant],
        )?;
        ticket.check()?;
        tx.commit()?;
        Ok(changed == 1)
    }
}
