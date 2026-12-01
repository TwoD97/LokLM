//! Default ELD 2.0.3 L60 detector used by the original application.
//! Port derived from Copyright 2023/2025 Nito T.M., Apache-2.0.
//! See vendor/eld-original/LICENSE and PROVENANCE.json. Cleanup/subsets are not
//! enabled by the original caller and are deliberately not exposed here.
use crate::qa::Language;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

const TABLE: &[u8] = include_bytes!("../vendor/eld-original/ngrams.bin");
const FLAGS: &[u8; 65536] = include_bytes!("../vendor/eld-original/unicode-flags.bin");
const META: &[u8] = include_bytes!("../vendor/eld-original/metadata.json");
pub const DETECTOR_VERSION: &str = "eld-2.0.3-L60-original";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Metadata {
    version: u32,
    languages: Vec<String>,
    average_scores: Vec<f64>,
    dictionary: Vec<u8>,
    lowercase: Vec<(u16, Vec<u16>)>,
}
struct Data {
    meta: Metadata,
    count: usize,
    base: usize,
}
fn uint(at: usize) -> usize {
    u32::from_le_bytes(TABLE[at..at + 4].try_into().expect("ELD table offset")) as usize
}
impl Data {
    fn record(&self, index: usize) -> &'static [u8] {
        &TABLE[self.base + uint(4 * (index + 1))..self.base + uint(4 * (index + 2))]
    }
    fn key(&self, index: usize) -> &'static [u8] {
        let record = self.record(index);
        &record[1..1 + usize::from(record[0])]
    }
    fn new() -> Self {
        let meta: Metadata = serde_json::from_slice(META).expect("Pinned ELD metadata");
        let count = uint(0);
        assert_eq!(meta.version, 1);
        assert_eq!(meta.languages.len(), 60);
        assert_eq!(meta.average_scores.len(), 60);
        assert_eq!(meta.dictionary.len(), 256);
        assert_eq!(count, 245106);
        assert!(meta.lowercase.windows(2).all(|p| p[0].0 < p[1].0));
        assert!(
            meta.lowercase
                .iter()
                .all(|(_, mapped)| mapped.iter().all(|u| !(0xd800..=0xdfff).contains(u)))
        );
        let data = Self {
            meta,
            count,
            base: 4 * (count + 2),
        };
        assert_eq!(uint(4), 0);
        assert_eq!(data.base + uint(4 * (count + 1)), TABLE.len());
        for i in 0..count {
            let record = data.record(i);
            let key_len = usize::from(record[0]);
            let score_count = usize::from(record[key_len + 1]);
            assert_eq!(record.len(), key_len + 2 + score_count * 2);
            assert!(record[key_len + 2..].chunks_exact(2).all(|p| p[0] < 60));
            if i > 0 {
                assert!(data.key(i - 1) < data.key(i));
            }
        }
        data
    }
    fn scores(&self, key: &[u8]) -> Option<&'static [u8]> {
        let mut left = 0;
        let mut right = self.count;
        while left < right {
            let middle = left + (right - left) / 2;
            match self.key(middle).cmp(key) {
                std::cmp::Ordering::Less => left = middle + 1,
                std::cmp::Ordering::Greater => right = middle,
                std::cmp::Ordering::Equal => {
                    let record = self.record(middle);
                    return Some(&record[usize::from(record[0]) + 2..]);
                }
            }
        }
        None
    }
}
fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(Data::new)
}
fn space(unit: u16) -> bool {
    matches!(unit,0x0009..=0x000d|0x0020|0x00a0|0x1680|0x2000..=0x200a|0x2028|0x2029|0x202f|0x205f|0x3000|0xfeff)
}
fn trim(mut text: &[u16]) -> &[u16] {
    while text.first().is_some_and(|&u| space(u)) {
        text = &text[1..];
    }
    while text.last().is_some_and(|&u| space(u)) {
        text = &text[..text.len() - 1];
    }
    text
}
fn apostrophe(unit: u16) -> bool {
    matches!(unit, 0x27 | 0x60 | 0x2019)
}

/// Original substring(0,1000), BMP separator regexp and JS lowercase behavior.
/// The pinned Unicode tables avoid drift from the compiler's Unicode version.
pub fn normalize_utf16(text: &[u16]) -> Vec<u16> {
    let text = &text[..text.len().min(1000)];
    let mut separated = Vec::with_capacity(text.len());
    let mut index = 0;
    while index < text.len() {
        if FLAGS[usize::from(text[index])] & 1 != 0 {
            separated.push(text[index]);
            index += 1;
            continue;
        }
        let start = index;
        while index < text.len() && FLAGS[usize::from(text[index])] & 1 == 0 {
            index += 1;
        }
        // The negative lookbehind backtracks over final apostrophes, retaining
        // them, rather than deleting an entire contraction or punctuation run.
        let run = &text[start..index];
        if let Some(last) = run.iter().rposition(|&u| !apostrophe(u)) {
            separated.push(32);
            separated.extend_from_slice(&run[last + 1..]);
        } else {
            separated.extend_from_slice(run);
        }
    }
    let separated = trim(&separated);
    let mut lowered = Vec::with_capacity(separated.len());
    let meta = &data().meta;
    for (index, &unit) in separated.iter().enumerate() {
        if unit == 0x03a3 {
            let before = separated[..index]
                .iter()
                .rev()
                .find(|&&u| FLAGS[usize::from(u)] & 4 == 0);
            let after = separated[index + 1..]
                .iter()
                .find(|&&u| FLAGS[usize::from(u)] & 4 == 0);
            if before.is_some_and(|&u| FLAGS[usize::from(u)] & 2 != 0)
                && after.is_none_or(|&u| FLAGS[usize::from(u)] & 2 == 0)
            {
                lowered.push(0x03c2);
                continue;
            }
        }
        if let Ok(index) = meta
            .lowercase
            .binary_search_by_key(&unit, |(code, _)| *code)
        {
            lowered.extend_from_slice(&meta.lowercase[index].1);
        } else {
            lowered.push(unit);
        }
    }
    lowered
}

fn byte_words(normalized: &[u16]) -> Vec<Vec<u8>> {
    let mut words = vec![];
    let mut encoded = vec![];
    let mut count = 0;
    for &unit in normalized {
        if unit < 128 {
            if unit == 32 {
                if !encoded.is_empty() {
                    words.push(std::mem::take(&mut encoded));
                }
                if count > 350 {
                    break;
                }
            } else {
                encoded.push(unit as u8);
            }
            count += 1;
        } else {
            // Normalization removes all surrogate units before lowercase.
            let c = char::from_u32(u32::from(unit)).expect("ELD normalized BMP scalar");
            let mut buffer = [0; 4];
            let bytes = c.encode_utf8(&mut buffer).as_bytes();
            encoded.extend(
                bytes
                    .iter()
                    .map(|&b| data().meta.dictionary[usize::from(b)]),
            );
            count += bytes.len();
        }
        if count > 380 {
            break;
        }
    }
    if !encoded.is_empty() {
        words.push(encoded);
    }
    words
}
fn ngrams(words: Vec<Vec<u8>>) -> BTreeSet<Vec<u8>> {
    let mut grams = BTreeSet::new();
    for word in words {
        let len = word.len().min(70);
        let mut j = 0;
        while j + 4 < len {
            let mut key = if j == 0 { vec![32] } else { vec![] };
            key.extend_from_slice(&word[j..j + 4]);
            grams.insert(key);
            j += 3;
        }
        let mut key = if j == 0 { vec![32] } else { vec![] };
        // Original substring has no end parameter: retain the tail past 70.
        key.extend_from_slice(&word[if len == 3 { 0 } else { len.saturating_sub(4) }..]);
        key.push(32);
        grams.insert(key);
    }
    grams
}

#[derive(Debug, Serialize)]
pub struct Detection {
    pub language: &'static str,
    pub scores: BTreeMap<&'static str, f64>,
    pub reliable: bool,
}
pub fn detect_utf16(text: &[u16]) -> Detection {
    let grams = ngrams(byte_words(&normalize_utf16(text)));
    let mut totals = [0u32; 60];
    for gram in &grams {
        if let Some(scores) = data().scores(gram) {
            for pair in scores.chunks_exact(2) {
                totals[usize::from(pair[0])] += u32::from(pair[1]) + 53;
            }
        }
    }
    let mut ordered = totals
        .iter()
        .enumerate()
        .filter(|(_, score)| **score > 0)
        .map(|(id, &score)| {
            let ngram_score = f64::from(score) / grams.len() as f64;
            (id, ngram_score / (ngram_score + 25.0))
        })
        .collect::<Vec<_>>();
    // JS sort is stable; equal scores retain numeric language-ID ordering.
    ordered.sort_by(|a, b| b.1.total_cmp(&a.1));
    let Some(&(winner, score)) = ordered.first() else {
        return Detection {
            language: "",
            scores: BTreeMap::new(),
            reliable: false,
        };
    };
    let meta = &data().meta;
    // Preserve 2.0.3's observed [1][0] behavior: this is the second language ID,
    // not its score. Changing it would be a detector behavior change, not parity.
    let next = ordered.get(1).map_or(0.0, |(id, _)| *id as f64);
    let reliable = grams.len() >= 3
        && !(meta.average_scores[winner] * 0.75 > score || 0.01 > (score - next).abs());
    Detection {
        language: &meta.languages[winner],
        reliable,
        scores: ordered
            .into_iter()
            .map(|(id, score)| (meta.languages[id].as_str(), score))
            .collect(),
    }
}
fn word(unit: u16) -> bool {
    matches!(unit,0x30..=0x39|0x41..=0x5a|0x5f|0x61..=0x7a)
}
fn german_fallback(text: &[u16]) -> bool {
    if text.iter().any(|u| {
        matches!(
            u,
            0x00c4 | 0x00d6 | 0x00dc | 0x00df | 0x00e4 | 0x00f6 | 0x00fc
        )
    }) {
        return true;
    }
    for term in [
        "was", "wie", "wer", "wo", "wann", "warum", "welche", "der", "die", "das", "ist", "sind",
        "und", "nicht", "ein", "eine",
    ] {
        for (at, window) in text.windows(term.len()).enumerate() {
            if (at == 0 || !word(text[at - 1]))
                && (at + window.len() == text.len() || !word(text[at + window.len()]))
                && window.iter().zip(term.bytes()).all(|(&u, b)| {
                    let lower = if (0x41..=0x5a).contains(&u) {
                        u + 32
                    } else {
                        u
                    };
                    lower == u16::from(b)
                })
            {
                return true;
            }
        }
    }
    false
}
pub fn response_language_utf16(text: &[u16], fallback: Language) -> Language {
    let text = trim(text);
    let detected = detect_utf16(text);
    if detected.reliable && !detected.language.is_empty() {
        return if detected.language == "de" {
            Language::De
        } else {
            Language::En
        };
    }
    if german_fallback(text) {
        Language::De
    } else {
        fallback
    }
}
pub fn response_language(text: &str, fallback: Language) -> Language {
    response_language_utf16(&text.encode_utf16().collect::<Vec<_>>(), fallback)
}
pub fn iso_language_utf16(text: &[u16]) -> Option<&'static str> {
    let text = trim(text);
    if text.len() < 40 {
        return None;
    }
    let result = detect_utf16(text);
    (result.reliable && !result.language.is_empty()).then_some(result.language)
}
pub fn chunk_language_utf16(text: &[u16]) -> Option<&'static str> {
    iso_language_utf16(text).map(|iso| match iso {
        "en" => "en",
        "de" => "de",
        _ => "other",
    })
}
