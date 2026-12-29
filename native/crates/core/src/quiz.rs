//! Deterministic Quiz planning, prompts, validation and completed-attempt scoring.
//! No storage, provider, grammar compiler, UI or model operation lives here.
//! Callers own workspace/session/revision admission and exact tokenizer limits.
//! Unlike the original, no citation is fabricated and completed submissions must
//! contain exactly one answer for every question. See QUIZ_NATIVE.md.
pub use crate::qa::Language;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashSet, sync::OnceLock};
use unicode_normalization::UnicodeNormalization;

pub const VERSION: &str = "loklm-original-quiz-core-v2";
pub const UNIT_MAX_TOKENS: u64 = 1600;
pub const UNIT_MIN_TOKENS: u64 = 120;
pub const PER_QUESTION_TOKEN_BUDGET: usize = 320;
pub const PER_UNIT_MAX_QUESTIONS: usize = 8;
pub const MAX_OUTPUT_TOKENS: usize = PER_UNIT_MAX_QUESTIONS * PER_QUESTION_TOKEN_BUDGET + 64;
pub const MAX_DOCUMENTS: usize = 4096;
pub const MAX_CHUNKS: usize = 50_000;
pub const MAX_TEXT_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
pub const MAX_RESPONSE_OBJECTS: usize = 4096;
pub const MAX_QUESTIONS: usize = 50_000;
const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;

#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
pub enum QuizError {
    #[error("Quiz input exceeds the {0} limit")]
    Limit(&'static str),
    #[error("Invalid Quiz input: {0}")]
    Invalid(&'static str),
    #[error("Question {0} does not belong to this attempt")]
    UnknownQuestion(i64),
    #[error("Question {0} was answered more than once")]
    DuplicateAnswer(i64),
    #[error("A completed attempt requires exactly one answer to every question")]
    IncompleteAttempt,
}
pub type Result<T> = std::result::Result<T, QuizError>;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Chunk {
    pub id: i64,
    pub document_id: i64,
    pub ordinal: i64,
    pub text: String,
    pub token_count: Option<u64>,
    pub page_from: Option<i64>,
    pub page_to: Option<i64>,
    pub heading_path: Option<Vec<String>>,
    pub language: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub doc_id: i64,
    pub doc_title: String,
    pub chunks: Vec<Chunk>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Unit {
    pub doc_id: i64,
    pub doc_title: String,
    pub chunks: Vec<Chunk>,
    pub tokens: u64,
    // Captured units from before v0.7.4 have no document-wide target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc_tokens: Option<u64>,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Plan {
    pub units: Vec<Unit>,
}

fn js_space(c: char) -> bool {
    matches!(c, '\u{0009}'..='\u{000d}'|'\u{0020}'|'\u{00a0}'|'\u{1680}'|'\u{2000}'..='\u{200a}'|'\u{2028}'|'\u{2029}'|'\u{202f}'|'\u{205f}'|'\u{3000}'|'\u{feff}')
}
fn trim(text: &str) -> &str {
    text.trim_matches(js_space)
}
fn valid_id(id: i64) -> bool {
    id > 0 && id as u64 <= MAX_SAFE_INTEGER
}
fn add_bytes(total: &mut usize, size: usize) -> Result<()> {
    *total = total
        .checked_add(size)
        .filter(|&n| n <= MAX_TEXT_BYTES)
        .ok_or(QuizError::Limit("material bytes"))?;
    Ok(())
}
fn admit_chunks(chunks: &[Chunk], total_bytes: &mut usize) -> Result<()> {
    if chunks.len() > MAX_CHUNKS {
        return Err(QuizError::Limit("chunk count"));
    }
    for chunk in chunks {
        if !valid_id(chunk.id)
            || !valid_id(chunk.document_id)
            || chunk.ordinal < 0
            || chunk.ordinal as u64 > MAX_SAFE_INTEGER
            || chunk.token_count.is_some_and(|n| n > MAX_SAFE_INTEGER)
        {
            return Err(QuizError::Invalid("chunk numeric fields"));
        }
        add_bytes(total_bytes, chunk.text.len())?;
        if let Some(headings) = &chunk.heading_path {
            if headings.len() > 1024 {
                return Err(QuizError::Limit("heading count"));
            }
            for heading in headings {
                add_bytes(total_bytes, heading.len())?;
            }
        }
        add_bytes(total_bytes, chunk.language.as_ref().map_or(0, String::len))?;
    }
    Ok(())
}
fn chunk_tokens(chunk: &Chunk) -> u64 {
    // ceil(JS UTF-16 length / 3.5), without floating-point rounding.
    chunk
        .token_count
        .unwrap_or_else(|| (chunk.text.encode_utf16().count() as u64 * 2).div_ceil(7))
}
fn add_tokens(a: u64, b: u64) -> Result<u64> {
    a.checked_add(b)
        .filter(|&n| n <= MAX_SAFE_INTEGER)
        .ok_or(QuizError::Limit("safe token sum"))
}

/// Electron v0.7.4 units.ts and prompts.ts. Keep JS rounding and operation
/// order. The target is guidance only, never a quota or acceptance limit.
pub fn unit_max_tokens(doc_tokens: u64) -> u64 {
    ((600.0 + doc_tokens as f64 / 60.0).round() as u64).min(UNIT_MAX_TOKENS)
}

pub fn target_question_count(tokens: u64, doc_tokens: u64) -> usize {
    if doc_tokens == 0 {
        return 1;
    }
    let doc = doc_tokens as f64;
    let target = 110.0 * doc / (doc + 9000.0);
    ((target * (tokens as f64 / doc)).round() as usize).clamp(1, PER_UNIT_MAX_QUESTIONS)
}

impl Plan {
    pub fn question_estimate(&self) -> usize {
        self.units
            .iter()
            .map(|unit| target_question_count(unit.tokens, unit.doc_tokens.unwrap_or(unit.tokens)))
            .sum()
    }
}

/// Individual chunks are never sliced. Absorption may cross headings or
/// exceed the document's nominal packing budget.
pub fn plan_quiz(documents: &[Document]) -> Result<Plan> {
    if documents.len() > MAX_DOCUMENTS {
        return Err(QuizError::Limit("document count"));
    }
    let mut total_bytes = 0;
    let mut total_chunks = 0usize;
    for document in documents {
        if !valid_id(document.doc_id) {
            return Err(QuizError::Invalid("document id"));
        }
        total_chunks = total_chunks
            .checked_add(document.chunks.len())
            .filter(|&n| n <= MAX_CHUNKS)
            .ok_or(QuizError::Limit("chunk count"))?;
        add_bytes(&mut total_bytes, document.doc_title.len())?;
        admit_chunks(&document.chunks, &mut total_bytes)?;
    }
    // Reserve all input strings and repeated per-unit labels before cloning.
    // A very large document title must not be multiplied without an output cap.
    let mut output_bytes = total_bytes;
    let mut units = Vec::new();
    for document in documents {
        let mut chunks: Vec<&Chunk> = document
            .chunks
            .iter()
            .filter(|c| !trim(&c.text).is_empty())
            .collect();
        chunks.sort_by_key(|c| c.ordinal);
        let doc_tokens = chunks
            .iter()
            .try_fold(0, |sum, c| add_tokens(sum, chunk_tokens(c)))?;
        let budget = unit_max_tokens(doc_tokens);
        let mut packs: Vec<(Vec<&Chunk>, u64)> = Vec::new();
        let mut current = Vec::new();
        let mut tokens = 0;
        let mut previous_section: Option<&str> = None;
        for chunk in chunks {
            let count = chunk_tokens(chunk);
            let section = chunk
                .heading_path
                .as_ref()
                .and_then(|p| p.first())
                .map(String::as_str);
            let section_changed = section
                .zip(previous_section)
                .is_some_and(|(new, old)| new != old);
            if !current.is_empty() && (section_changed || add_tokens(tokens, count)? > budget) {
                packs.push((std::mem::take(&mut current), tokens));
                tokens = 0;
            }
            current.push(chunk);
            tokens = add_tokens(tokens, count)?;
            if section.is_some() {
                previous_section = section;
            }
        }
        if !current.is_empty() {
            packs.push((current, tokens));
        }
        // With admitted nonnegative token counts, only the leading pack can
        // remain small. Absorb it forward, and all later small packs backward.
        // This is the original order without repeatedly shifting the whole Vec.
        let mut absorbed: Vec<(Vec<&Chunk>, u64)> = Vec::new();
        for (chunks, tokens) in packs {
            if let Some(previous) = absorbed.last_mut()
                && (previous.1 < UNIT_MIN_TOKENS || tokens < UNIT_MIN_TOKENS)
            {
                previous.1 = add_tokens(previous.1, tokens)?;
                previous.0.extend(chunks);
            } else {
                absorbed.push((chunks, tokens));
            }
        }
        for (chunks, tokens) in absorbed {
            // Strict > keeps the first largest chunk in a tie, as JavaScript.
            let mut largest = chunks[0];
            for &chunk in &chunks[1..] {
                if chunk_tokens(chunk) > chunk_tokens(largest) {
                    largest = chunk;
                }
            }
            let title = largest
                .heading_path
                .as_ref()
                .and_then(|p| p.last())
                .unwrap_or(&document.doc_title);
            add_bytes(&mut output_bytes, document.doc_title.len())?;
            add_bytes(&mut output_bytes, title.len())?;
            units.push(Unit {
                doc_id: document.doc_id,
                doc_title: document.doc_title.clone(),
                chunks: chunks.into_iter().cloned().collect(),
                tokens,
                doc_tokens: Some(doc_tokens),
                title: title.clone(),
            });
        }
    }
    Ok(Plan { units })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptInput {
    pub language: Language,
    pub doc_title: String,
    pub unit_title: String,
    pub grounding_block: String,
}

/// Exact captured original schema. Returning it does not compile a grammar or
/// authorize unconstrained fallback. Native provider integration is separate.
pub fn question_list_schema() -> Value {
    json!({
        "type": "array", "minItems": 1, "maxItems": PER_UNIT_MAX_QUESTIONS,
        "items": {"type": "object", "properties": {
            "stem": {"type": "string", "minLength": 8, "maxLength": 220},
            "options": {"type": "array", "items": {"type": "string", "minLength": 1, "maxLength": 140}, "minItems": 4, "maxItems": 4},
            "correct_index": {"enum": [0, 1, 2, 3]},
            "explanation": {"type": "string", "minLength": 8, "maxLength": 280},
            "source_chunk_ids": {"type": "array", "items": {"type": "integer"}, "minItems": 1}
        }}
    })
}

pub fn build_prompt(input: &PromptInput) -> Result<String> {
    prompt_with_target(input, None)
}

fn prompt_with_target(input: &PromptInput, target: Option<usize>) -> Result<String> {
    let mut bytes = 0;
    for value in [&input.doc_title, &input.unit_title, &input.grounding_block] {
        add_bytes(&mut bytes, value.len())?;
    }
    let PromptInput {
        language,
        doc_title,
        unit_title,
        grounding_block,
    } = input;
    let max = PER_UNIT_MAX_QUESTIONS;
    let coverage = match (language, target) {
        (Language::De, Some(n)) => format!(
            "- Decke den Stoff DICHT ab: schreibe für JEDE eigenständige, prüfungswürdige Information eine eigene Frage. Ziel sind etwa {n} Fragen (mindestens 1, höchstens {max}). Schöpfe den echten Prüfstoff voll aus."
        ),
        (Language::En, Some(n)) => format!(
            "- Cover the material DENSELY: write a separate question for EVERY distinct, exam-worthy piece of information. Aim for about {n} questions (at least 1, at most {max}). Exhaust the real testable content."
        ),
        (Language::De, None) => format!(
            "- Schreibe so viele Fragen, wie nötig sind, um ALLE wichtigen Informationen des Quellmaterials abzudecken (mindestens 1, höchstens {max}). Du entscheidest die Anzahl anhand des Inhalts — nicht anhand der Textlänge."
        ),
        (Language::En, None) => format!(
            "- Write as many questions as needed to cover ALL the important information in the source material (at least 1, at most {max}). YOU decide the count from the content — not from the text length."
        ),
    };
    Ok(match language {
        Language::De => format!(
            r#"Du schreibst Multiple-Choice-Fragen für eine Studierende.

Dokument: {doc_title}
Abschnitt: {unit_title}

Quellmaterial (jeder Eintrag ist ein zitierbarer Chunk — nutze NUR dieses Material):
{grounding_block}

Anforderungen:
{coverage}
- Keine Füllfragen: jede Frage muss eine eigenständige, prüfungswürdige Information testen. Wenn das Material nur eine Kernaussage hat, schreibe nur eine Frage.
- Alle Fragen klar voneinander verschieden, ausschließlich auf dem Quellmaterial oben basierend.
- Frage nach genau einer ausdrücklich genannten Tatsache pro Frage. Wenn die Quelle nur sagt, wann etwas stattfand, frage nach dem Zeitpunkt. Leite daraus keinen Zweck und keine zusätzlichen Beteiligten ab.
- Jede Frage hat genau 4 Antwortmöglichkeiten — ALLE VIER MÜSSEN UNTERSCHIEDLICH sein (keine Duplikate, keine Umformulierungen derselben Antwort), alle plausibel und vom gleichen Typ, genau EINE richtig.
- Die richtige Antwort muss eine inhaltliche Aussage sein — niemals "alle/keine der genannten".
- Begründe die richtige Antwort in einem kurzen, vollständigen deutschen Satz mit eigenen Worten. Übernimm keine fremdsprachigen Zitate und erkläre keine falschen Optionen.
- "source_chunk_ids" enthält nur Chunk-IDs, die oben tatsächlich vorkommen, primär zuerst.

Antworte AUSSCHLIESSLICH mit einem JSON-Array:
[
  {{
    "stem": "...",
    "options": ["A", "B", "C", "D"],
    "correct_index": 0,
    "explanation": "...",
    "source_chunk_ids": [1, 2]
  }}
]

Kein Vorspann, kein Code-Block, keine zusätzlichen Felder.

/no_think"#
        ),
        Language::En => format!(
            r#"Write multiple-choice questions for a learner.

Document: {doc_title}
Section: {unit_title}

Source material (each entry is a citable chunk — use ONLY this material):
{grounding_block}

Requirements:
{coverage}
- No filler: every question must test a distinct, exam-worthy piece of information. If the material carries only one key idea, write only one question.
- All questions clearly distinct from each other, grounded solely in the source material above.
- Ask about one fact explicitly stated in the source per question. If the source only says when something happened, ask when it happened. Do not infer its purpose or who participated.
- Each question has exactly 4 options — ALL FOUR MUST BE DISTINCT (no duplicates, no rewordings of the same answer), all plausible and of the same kind, exactly ONE correct.
- The correct answer must be a substantive statement — never "all/none of the above".
- Explain why the correct answer is right in one short, complete English sentence using your own words. Do not quote another language or explain the distractors.
- "source_chunk_ids" lists only chunk ids that actually appear above, primary first.

Reply with ONLY a JSON array:
[
  {{
    "stem": "...",
    "options": ["A", "B", "C", "D"],
    "correct_index": 0,
    "explanation": "...",
    "source_chunk_ids": [1, 2]
  }}
]

No preamble, no code fences, no extra fields.

/no_think"#
        ),
    })
}

fn collapse_space(text: &str) -> String {
    let mut result = String::new();
    let mut pending = false;
    for c in text.chars() {
        if js_space(c) {
            pending = !result.is_empty();
        } else {
            if pending {
                result.push(' ');
                pending = false;
            }
            result.push(c);
        }
    }
    result
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerationPlan {
    #[serde(skip)]
    pub system_prompt: &'static str,
    pub prompt: String,
    pub json_schema: Value,
    pub max_tokens: usize,
    pub no_think: bool,
}

/// Original a38ea025 standard-depth session prompt bytes in the selected deck
/// language. See QUIZ_GENERATION_PROFILE.md.
pub fn system_prompt(language: Language) -> &'static str {
    match language {
        Language::En => include_str!("quiz_prompts/en-standard.txt"),
        Language::De => include_str!("quiz_prompts/de-standard.txt"),
    }
}

fn generation_system_prompt(language: Language) -> &'static str {
    match language {
        Language::En => concat!(
            include_str!("quiz_prompts/en-standard.txt"),
            "\n\nFor quizzes, every premise in a question must come directly from the cited source. Copy names and identifiers exactly, including every letter, digit, and hyphen. Do not add a role, event type, or other detail the source does not state."
        ),
        Language::De => concat!(
            include_str!("quiz_prompts/de-standard.txt"),
            "\n\nBei Quizfragen muss jede Voraussetzung direkt aus der zitierten Quelle stammen. Übernimm Namen und Kennungen genau, einschließlich aller Buchstaben, Ziffern und Bindestriche. Ergänze keine Rollen, Terminarten oder sonstigen Details, die die Quelle nicht nennt."
        ),
    }
}

/// Prepare one per-unit call; an empty unit makes no call. Never clips
/// source text or substitutes a model. The output budget is not context admission.
pub fn prepare_unit(language: Language, unit: &Unit) -> Result<Option<GenerationPlan>> {
    let mut bytes = 0;
    admit_chunks(&unit.chunks, &mut bytes)?;
    if unit.chunks.is_empty() {
        return Ok(None);
    }
    let grounding_block = unit
        .chunks
        .iter()
        .map(|c| format!("[chunk:{}] {}", c.id, collapse_space(&c.text)))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(Some(GenerationPlan {
        system_prompt: generation_system_prompt(language),
        prompt: prompt_with_target(
            &PromptInput {
                language,
                doc_title: unit.doc_title.clone(),
                unit_title: unit.title.clone(),
                grounding_block,
            },
            unit.doc_tokens
                .map(|doc| target_question_count(unit.tokens, doc)),
        )?,
        json_schema: question_list_schema(),
        max_tokens: MAX_OUTPUT_TOKENS,
        no_think: true,
    }))
}

/// Original NFKC, whole-string lowercase, non-letter/non-number collapse.
/// No semantic deduplication is implied. Transport callers must bound input.
pub fn normalize_for_compare(text: &str) -> String {
    static NON_ALNUM: OnceLock<Regex> = OnceLock::new();
    let lowered = text.nfkc().collect::<String>().to_lowercase();
    NON_ALNUM
        .get_or_init(|| Regex::new(r"[^\p{L}\p{N}]+").expect("fixed Unicode regex"))
        .replace_all(&lowered, " ")
        .trim()
        .to_owned()
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub stem: String,
    pub options: [String; 4],
    pub correct_index: usize,
    pub explanation: String,
    pub source_chunk_ids: Vec<i64>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RejectionReason {
    InvalidShape,
    EmptyStem,
    InvalidOptions,
    DuplicateOptions,
    InvalidCorrectIndex,
    LazyCorrectOption,
    EmptyExplanation,
    NoAllowedCitation,
    UnsupportedStemIdentifier,
    MalformedJson,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Rejection {
    pub object_index: usize,
    pub reason: RejectionReason,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ParseReport {
    pub questions: Vec<Question>,
    pub rejected: Vec<Rejection>,
    pub truncated_tail: bool,
}

fn integer(value: &Value) -> Option<i64> {
    let number = value.as_f64()?;
    (number.is_finite() && number.fract() == 0.0 && number.abs() <= MAX_SAFE_INTEGER as f64)
        .then_some(number as i64)
}
fn validate_question(
    value: &Value,
    allowed: &HashSet<i64>,
) -> std::result::Result<Question, RejectionReason> {
    use RejectionReason::*;
    let object = value.as_object().ok_or(InvalidShape)?;
    let stem = object
        .get("stem")
        .and_then(Value::as_str)
        .map(trim)
        .filter(|s| !s.is_empty())
        .ok_or(EmptyStem)?;
    let values = object
        .get("options")
        .and_then(Value::as_array)
        .filter(|a| a.len() == 4)
        .ok_or(InvalidOptions)?;
    let options: Vec<String> = values
        .iter()
        .map(|value| {
            value
                .as_str()
                .map(trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .ok_or(InvalidOptions)
        })
        .collect::<std::result::Result<_, _>>()?;
    if options
        .iter()
        .map(|s| normalize_for_compare(s))
        .collect::<HashSet<_>>()
        .len()
        != 4
    {
        return Err(DuplicateOptions);
    }
    let correct_index = object
        .get("correct_index")
        .and_then(integer)
        .filter(|&i| (0..=3).contains(&i))
        .ok_or(InvalidCorrectIndex)? as usize;
    let correct = normalize_for_compare(&options[correct_index]);
    if [
        "all of the above",
        "none of the above",
        "all the above",
        "alle der oben genannten",
        "keine der oben genannten",
        "alle oben genannten",
        "alle genannten",
        "keine der genannten",
    ]
    .iter()
    .any(|pattern| correct.starts_with(pattern))
    {
        return Err(LazyCorrectOption);
    }
    let explanation = object
        .get("explanation")
        .and_then(Value::as_str)
        .map(trim)
        .filter(|s| !s.is_empty())
        .ok_or(EmptyExplanation)?;
    let source_chunk_ids: Vec<i64> = object
        .get("source_chunk_ids")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(integer)
        .filter(|id| allowed.contains(id))
        .collect();
    if source_chunk_ids.is_empty() {
        return Err(NoAllowedCitation);
    }
    Ok(Question {
        stem: stem.to_owned(),
        options: options.try_into().map_err(|_| InvalidOptions)?,
        correct_index,
        explanation: explanation.to_owned(),
        source_chunk_ids,
    })
}

fn strip_code_fences(raw: &str) -> String {
    static LEADING: OnceLock<Regex> = OnceLock::new();
    static TRAILING: OnceLock<Regex> = OnceLock::new();
    let leading = LEADING.get_or_init(|| Regex::new(r"(?i)^[^\[{]*```(?:json)?[\x09-\x0d\x20\u{00a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}]*").expect("fixed code fence regex"));
    let trailing =
        TRAILING.get_or_init(|| Regex::new(r"```[^`]*$").expect("fixed code fence regex"));
    let value = leading.replace(raw, "");
    trim(&trailing.replace(&value, "")).to_owned()
}

/// Brace-salvage original complete objects, independently validate each, and keep
/// a valid prefix before malformed/truncated output. IDs come only from `allowed`;
/// the first allowed ID is never invented as a replacement citation. This does
/// not prove factual grounding or enforce every schema string-length constraint.
pub fn parse_and_validate(raw: &str, allowed: &[i64]) -> Result<ParseReport> {
    parse_with_question_check(raw, allowed, |_| Ok(()))
}

fn parse_with_question_check(
    raw: &str,
    allowed: &[i64],
    check: impl Fn(&Question) -> std::result::Result<(), RejectionReason>,
) -> Result<ParseReport> {
    if raw.len() > MAX_RESPONSE_BYTES {
        return Err(QuizError::Limit("response bytes"));
    }
    if allowed.len() > MAX_CHUNKS {
        return Err(QuizError::Limit("allowed chunk count"));
    }
    if allowed.iter().any(|&id| !valid_id(id)) {
        return Err(QuizError::Invalid("allowed chunk id"));
    }
    let allowed: HashSet<_> = allowed.iter().copied().collect();
    let cleaned = strip_code_fences(raw);
    let mut spans = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    let mut in_string = false;
    let mut escaped = false;
    for (i, byte) in cleaned.bytes().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' => {
                if depth == 0 {
                    start = i;
                }
                depth += 1;
            }
            b'}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    if spans.len() == MAX_RESPONSE_OBJECTS {
                        return Err(QuizError::Limit("response object count"));
                    }
                    spans.push(&cleaned[start..=i]);
                }
            }
            _ => {}
        }
    }
    let mut report = ParseReport {
        questions: Vec::new(),
        rejected: Vec::new(),
        truncated_tail: depth > 0,
    };
    for (object_index, span) in spans.into_iter().enumerate() {
        let value: Value = match serde_json::from_str(span) {
            Ok(value) => value,
            Err(_) => {
                report.rejected.push(Rejection {
                    object_index,
                    reason: RejectionReason::MalformedJson,
                });
                break;
            }
        };
        match validate_question(&value, &allowed)
            .and_then(|question| check(&question).map(|()| question))
        {
            Ok(question) => report.questions.push(question),
            Err(reason) => report.rejected.push(Rejection {
                object_index,
                reason,
            }),
        }
    }
    Ok(report)
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UnitQuestion {
    #[serde(flatten)]
    pub question: Question,
    pub theme_title: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct UnitResult {
    pub questions: Vec<UnitQuestion>,
    pub rejected: Vec<Rejection>,
    pub truncated_tail: bool,
    pub valid_omitted: usize,
}

/// Original normalized stem dedup and eight-question unit ceiling. No retry or
/// provider call is made; discarded candidates never become durable questions.
pub fn parse_unit_questions(
    raw: &str,
    unit: &Unit,
    accepted_stems: &[String],
) -> Result<UnitResult> {
    if accepted_stems.len() > MAX_QUESTIONS {
        return Err(QuizError::Limit("accepted stem count"));
    }
    let mut bytes = 0;
    admit_chunks(&unit.chunks, &mut bytes)?;
    add_bytes(&mut bytes, unit.title.len())?;
    for stem in accepted_stems {
        add_bytes(&mut bytes, stem.len())?;
    }
    let allowed: Vec<_> = unit.chunks.iter().map(|c| c.id).collect();
    // Check source identifier families such as BETA-62. Restrict this check
    // to the stem so numeric distractors can still be generated deliberately.
    static IDENTIFIER: OnceLock<Regex> = OnceLock::new();
    let identifier = IDENTIFIER
        .get_or_init(|| Regex::new(r"\b([A-Z]{2,})-[0-9]+\b").expect("fixed identifier pattern"));
    let mut families = HashSet::new();
    let mut identifiers = HashSet::new();
    for token in unit
        .chunks
        .iter()
        .flat_map(|chunk| identifier.captures_iter(&chunk.text))
    {
        let (full, [family]) = token.extract();
        families.insert(family);
        identifiers.insert(full);
    }
    let report = parse_with_question_check(raw, &allowed, |question| {
        if !families.is_empty()
            && identifier.captures_iter(&question.stem).any(|token| {
                let (full, [family]) = token.extract();
                families.contains(family) && !identifiers.contains(full)
            })
        {
            return Err(RejectionReason::UnsupportedStemIdentifier);
        }
        Ok(())
    })?;
    let mut seen = HashSet::new();
    let mut normalized_bytes = 0;
    for stem in accepted_stems {
        let normalized = normalize_for_compare(stem);
        add_bytes(&mut normalized_bytes, normalized.len())?;
        seen.insert(normalized);
    }
    let mut output_bytes = raw.len();
    let mut questions = Vec::new();
    let valid_candidates = report.questions.len();
    for question in report.questions {
        if questions.len() == PER_UNIT_MAX_QUESTIONS {
            break;
        }
        if seen.insert(normalize_for_compare(&question.stem)) {
            add_bytes(&mut output_bytes, unit.title.len())?;
            questions.push(UnitQuestion {
                question,
                theme_title: unit.title.clone(),
            });
        }
    }
    Ok(UnitResult {
        valid_omitted: valid_candidates - questions.len(),
        questions,
        rejected: report.rejected,
        truncated_tail: report.truncated_tail,
    })
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScorableQuestion {
    pub id: i64,
    pub correct_index: i64,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmittedAnswer {
    pub question_id: i64,
    pub selected_index: i64,
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScoredAnswer {
    pub question_id: i64,
    pub selected_index: i64,
    pub correct: bool,
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Score {
    pub scored: Vec<ScoredAnswer>,
    pub score: usize,
}

/// Completed submissions only: drafts are a future persistence/UI concern.
/// Reject duplicates, unknown IDs, incomplete sets and invalid option indices;
/// preserve original answer order and valid-complete-set correctness/score.
pub fn score_answers(questions: &[ScorableQuestion], answers: &[SubmittedAnswer]) -> Result<Score> {
    if questions.len() > MAX_QUESTIONS || answers.len() > MAX_QUESTIONS {
        return Err(QuizError::Limit("question or answer count"));
    }
    if questions.is_empty() {
        return Err(QuizError::Invalid("empty completed deck"));
    }
    let mut correct_by_id = std::collections::HashMap::new();
    for question in questions {
        if !valid_id(question.id) || !(0..=3).contains(&question.correct_index) {
            return Err(QuizError::Invalid("scorable question"));
        }
        if correct_by_id
            .insert(question.id, question.correct_index)
            .is_some()
        {
            return Err(QuizError::Invalid("duplicate deck question"));
        }
    }
    let mut seen = HashSet::new();
    let mut scored = Vec::with_capacity(answers.len());
    let mut score = 0;
    for answer in answers {
        let correct_index = correct_by_id
            .get(&answer.question_id)
            .ok_or(QuizError::UnknownQuestion(answer.question_id))?;
        if !seen.insert(answer.question_id) {
            return Err(QuizError::DuplicateAnswer(answer.question_id));
        }
        if !(0..=3).contains(&answer.selected_index) {
            return Err(QuizError::Invalid("selected option index"));
        }
        let correct = answer.selected_index == *correct_index;
        score += usize::from(correct);
        scored.push(ScoredAnswer {
            question_id: answer.question_id,
            selected_index: answer.selected_index,
            correct,
        });
    }
    if seen.len() != questions.len() {
        return Err(QuizError::IncompleteAttempt);
    }
    Ok(Score { scored, score })
}
