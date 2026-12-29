//! Original account-level organizer.v1. No workspace DB migration or reminders.
use crate::{Error, Result, crypto, session::Ticket, vault::Vault};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const KEY: &str = "organizer.v1";
const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_ITEMS: usize = 10_000;
const MAX_REVISION: u64 = 9_007_199_254_740_991;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Notes,
    Tasks,
    Events,
}
impl Kind {
    fn key(self) -> &'static str {
        match self {
            Self::Notes => "notes",
            Self::Tasks => "tasks",
            Self::Events => "events",
        }
    }
}
fn invalid(message: &str) -> Error {
    Error::Invalid(format!("ORGANIZER_INVALID: {message}"))
}
fn conflict() -> Error {
    Error::Invalid(
        "ORGANIZER_CONFLICT: This item changed. Reload before saving or deleting.".into(),
    )
}
fn whitespace(c: char) -> bool {
    matches!(c, '\u{0009}'..='\u{000d}'|'\u{0020}'|'\u{00a0}'|'\u{1680}'|'\u{2000}'..='\u{200a}'|'\u{2028}'|'\u{2029}'|'\u{202f}'|'\u{205f}'|'\u{3000}'|'\u{feff}')
}
fn text(value: &Value, max: usize, required: bool) -> Result<String> {
    let value = value.as_str().ok_or_else(|| invalid("Expected text"))?;
    if value.encode_utf16().count() > max || value.contains('\0') {
        return Err(invalid("Text limit exceeded or NUL present"));
    }
    let value = if required {
        value.trim_matches(whitespace)
    } else {
        value
    };
    if required && value.is_empty() {
        return Err(invalid("Title is required"));
    }
    Ok(value.into())
}
fn id(value: &Value) -> Result<&str> {
    let id = value.as_str().ok_or_else(|| invalid("Invalid item ID"))?;
    if id.len() != 36
        || !id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
    {
        return Err(invalid("Invalid item ID"));
    }
    Ok(id)
}
fn revision(value: &Value) -> Result<u64> {
    let number = value.as_f64().ok_or_else(|| invalid("Revision required"))?;
    if number.fract() != 0.0 || number < 1.0 || number >= MAX_REVISION as f64 {
        return Err(invalid("Invalid item revision"));
    }
    Ok(number as u64)
}
fn days(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}
fn digits(s: &str) -> Option<u32> {
    if s.bytes().all(|b| b.is_ascii_digit()) {
        s.parse().ok()
    } else {
        None
    }
}
fn valid_date(s: &str) -> bool {
    if s.len() != 10 || !s.is_ascii() || &s[4..5] != "-" || &s[7..8] != "-" {
        return false;
    }
    match (digits(&s[..4]), digits(&s[5..7]), digits(&s[8..])) {
        (Some(y), Some(m), Some(d)) => y > 0 && d > 0 && d <= days(y as i32, m),
        _ => false,
    }
}
fn valid_time(s: &str) -> bool {
    s.len() == 5
        && s.is_ascii()
        && &s[2..3] == ":"
        && digits(&s[..2]).is_some_and(|h| h < 24)
        && digits(&s[3..]).is_some_and(|m| m < 60)
}
fn civil_days(mut year: i32, month: u32, day: u32) -> i64 {
    year -= i32::from(month <= 2);
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = month as i32 + if month > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + day as i32 - 1;
    i64::from(era) * 146097 + i64::from(yoe * 365 + yoe / 4 - yoe / 100 + doy) - 719468
}
fn optional(value: &Value, check: fn(&str) -> bool) -> bool {
    value.is_null() || value.as_str().is_some_and(check)
}
fn fields(kind: Kind, value: &Value) -> Result<Value> {
    if !value.is_object() {
        return Err(invalid("Expected an item object"));
    }
    let mut result = json!({"title":text(&value["title"],200,true)?});
    match kind {
        Kind::Notes => result["body"] = json!(text(&value["body"], 100_000, false)?),
        Kind::Tasks => {
            if !value["completed"].is_boolean()
                || value.get("dueDate").is_none()
                || !optional(&value["dueDate"], valid_date)
            {
                return Err(invalid("Invalid completion or due date"));
            }
            result["completed"] = value["completed"].clone();
            result["dueDate"] = value["dueDate"].clone();
        }
        Kind::Events => {
            if !value["date"].as_str().is_some_and(valid_date)
                || value.get("startTime").is_none()
                || value.get("endTime").is_none()
                || !optional(&value["startTime"], valid_time)
                || !optional(&value["endTime"], valid_time)
                || (value["endTime"].is_string()
                    && (value["startTime"].is_null()
                        || value["endTime"].as_str() <= value["startTime"].as_str()))
            {
                return Err(invalid("Invalid date or same-day time range"));
            }
            for key in ["date", "startTime", "endTime"] {
                result[key] = value[key].clone();
            }
            result["details"] = json!(text(&value["details"], 10_000, false)?);
        }
    }
    Ok(result)
}
fn timestamp(value: &Value) -> bool {
    let Some(s) = value.as_str().filter(|s| s.is_ascii()) else {
        return false;
    };
    let (year, tail) = if s.len() == 24 {
        (digits(&s[..4]).map(|v| v as i32), &s[4..])
    } else if s.len() == 27 && matches!(&s[..1], "+" | "-") {
        (
            digits(&s[1..7]).map(|v| {
                if &s[..1] == "-" {
                    -(v as i32)
                } else {
                    v as i32
                }
            }),
            &s[7..],
        )
    } else {
        return false;
    };
    let Some(y) = year else {
        return false;
    };
    // Date.toISOString uses extended years only outside 0000..9999.
    if s.len() == 27 && (0..=9999).contains(&y) {
        return false;
    }
    if &tail[0..1] != "-"
        || &tail[3..4] != "-"
        || &tail[6..7] != "T"
        || &tail[9..10] != ":"
        || &tail[12..13] != ":"
        || &tail[15..16] != "."
        || &tail[19..] != "Z"
    {
        return false;
    }
    matches!((digits(&tail[1..3]),digits(&tail[4..6])),(Some(m),Some(d)) if d>0&&d<=days(y,m))
        && digits(&tail[7..9]).is_some_and(|h| h < 24)
        && digits(&tail[10..12]).is_some_and(|m| m < 60)
        && digits(&tail[13..15]).is_some_and(|s| s < 60)
        && digits(&tail[16..19]).is_some()
        && {
            let m = digits(&tail[1..3]).unwrap();
            let d = digits(&tail[4..6]).unwrap();
            let seconds = i64::from(
                digits(&tail[7..9]).unwrap() * 3600
                    + digits(&tail[10..12]).unwrap() * 60
                    + digits(&tail[13..15]).unwrap(),
            );
            let ms = civil_days(y, m, d) * 86_400_000
                + seconds * 1000
                + i64::from(digits(&tail[16..19]).unwrap());
            ms.abs() <= 8_640_000_000_000_000
        }
}
fn now() -> Result<String> {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| invalid("Clock before Unix epoch"))?
        .as_millis();
    let z = (ms / 86_400_000) as i64 + 719468;
    let era = z / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    y += i64::from(m <= 2);
    if !(1970..=9999).contains(&y) {
        return Err(invalid("Clock outside supported range"));
    }
    let sec = ms / 1000;
    Ok(format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        sec / 3600 % 24,
        sec / 60 % 60,
        sec % 60,
        ms % 1000
    ))
}
fn new_id() -> String {
    let mut b = crypto::random::<16>();
    b[6] = (b[6] & 15) | 64;
    b[8] = (b[8] & 63) | 128;
    let h = hex::encode(b);
    format!(
        "{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    )
}
impl Vault {
    pub fn organizer(&self, ticket: &Ticket) -> Result<Value> {
        ticket.check()?;
        let Some(raw) = self.body["kv"].get(KEY) else {
            return Ok(json!({"schemaVersion":1,"notes":[],"tasks":[],"events":[]}));
        };
        let corrupt = || {
            Error::Invalid(
                "ORGANIZER_CORRUPT: Organizer data could not be read. No data was changed.".into(),
            )
        };
        let raw = raw
            .as_str()
            .filter(|s| s.len() <= MAX_BYTES)
            .ok_or_else(corrupt)?;
        let mut stored: Value = serde_json::from_str(raw).map_err(|_| corrupt())?;
        if stored["schemaVersion"].as_f64() != Some(1.0) {
            return Err(corrupt());
        }
        stored["schemaVersion"] = json!(1);
        for kind in [Kind::Notes, Kind::Tasks, Kind::Events] {
            let items = stored[kind.key()]
                .as_array_mut()
                .filter(|v| v.len() <= MAX_ITEMS)
                .ok_or_else(corrupt)?;
            let mut seen = HashSet::new();
            for item in items {
                ticket.check()?;
                let key = id(&item["id"]).map_err(|_| corrupt())?.to_owned();
                // Electron treats 1, 1.0 and 1e0 as the same safe integer.
                // Canonicalize before the exact u64 checks in save and delete.
                item["revision"] = json!(revision(&item["revision"]).map_err(|_| corrupt())?);
                if !seen.insert(key)
                    || !timestamp(&item["createdAt"])
                    || !timestamp(&item["updatedAt"])
                {
                    return Err(corrupt());
                }
                let normalized = fields(kind, item).map_err(|_| corrupt())?;
                for (key, value) in normalized.as_object().unwrap() {
                    item[key] = value.clone();
                }
            }
        }
        ticket.check()?;
        Ok(stored)
    }
    pub fn save_organizer(
        &mut self,
        kind: Kind,
        input: &Value,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<Value> {
        ticket.check()?;
        let mut saved = fields(kind, input)?;
        let mut snapshot = self.organizer(ticket)?;
        let items = snapshot[kind.key()].as_array_mut().unwrap();
        let time = now()?;
        if input.get("id").is_none() {
            if input.get("revision").is_some() {
                return Err(invalid("A new item cannot have a revision"));
            }
            if items.len() >= MAX_ITEMS {
                return Err(Error::Invalid(
                    "ORGANIZER_LIMIT: There are too many items. Remove an item before adding another."
                        .into(),
                ));
            }
            let mut id = new_id();
            while items.iter().any(|v| v["id"] == id) {
                ticket.check()?;
                id = new_id();
            }
            saved["id"] = json!(id);
            saved["revision"] = json!(1);
            saved["createdAt"] = json!(time);
            saved["updatedAt"] = json!(time);
            items.push(saved.clone());
        } else {
            let key = id(&input["id"])?;
            let rev = revision(&input["revision"])?;
            let previous = items
                .iter_mut()
                .find(|v| v["id"] == key)
                .filter(|v| v["revision"].as_u64() == Some(rev))
                .ok_or_else(conflict)?;
            if rev + 1 >= MAX_REVISION {
                return Err(invalid("Revision exhausted"));
            }
            // Only replace validated fields. Preserve metadata already in the
            // vault without letting an input object inject arbitrary keys.
            previous
                .as_object_mut()
                .unwrap()
                .append(saved.as_object_mut().unwrap());
            previous["revision"] = json!(rev + 1);
            previous["updatedAt"] = json!(time);
            saved = previous.clone();
        }
        self.commit_organizer(snapshot, path, ticket)?;
        Ok(saved)
    }
    pub fn delete_organizer(
        &mut self,
        kind: Kind,
        input: &Value,
        path: &Path,
        ticket: &Ticket,
    ) -> Result<()> {
        ticket.check()?;
        let key = id(&input["id"])?;
        let rev = revision(&input["revision"])?;
        let mut snapshot = self.organizer(ticket)?;
        let items = snapshot[kind.key()].as_array_mut().unwrap();
        let index = items
            .iter()
            .position(|v| v["id"] == key && v["revision"].as_u64() == Some(rev))
            .ok_or_else(conflict)?;
        items.remove(index);
        self.commit_organizer(snapshot, path, ticket)
    }
    fn commit_organizer(&mut self, snapshot: Value, path: &Path, ticket: &Ticket) -> Result<()> {
        let raw = serde_json::to_string(&snapshot)?;
        if raw.len() > MAX_BYTES {
            return Err(Error::Invalid(
                "ORGANIZER_LIMIT: Organizer storage is full. Shorten or remove an item and try again."
                    .into(),
            ));
        }
        ticket.check()?;
        let old = self.body["kv"]
            .as_object_mut()
            .ok_or(Error::Authentication)?
            .insert(KEY.into(), json!(raw));
        if let Err(error) = ticket.check().and_then(|_| self.persist(path)) {
            let kv = self.body["kv"].as_object_mut().unwrap();
            if let Some(old) = old {
                kv.insert(KEY.into(), old);
            } else {
                kv.remove(KEY);
            }
            return Err(error);
        }
        // Cancellation after a durable commit suppresses publication; do not
        // falsely restore only the in-memory state after persistence succeeded.
        ticket.check()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn organizer_local_dates_match_for_events_and_due_tasks() {
        for (day, valid) in [
            ("0001-01-01", true),
            ("0099-12-31", true),
            ("1900-02-29", false),
            ("2000-02-29", true),
            ("2100-02-29", false),
            ("2400-02-29", true),
            ("2028-04-31", false),
            ("2028-04-30", true),
            ("9999-12-31", true),
            ("10000-01-01", false),
            ("2028-02-29Z", false),
            ("2028-02-٢", false),
        ] {
            let task = json!({"title":"Due","completed":false,"dueDate":day});
            let event = json!({
                "title":"All day","date":day,"startTime":null,"endTime":null,"details":""
            });
            assert_eq!(fields(Kind::Tasks, &task).is_ok(), valid, "{day}");
            assert_eq!(fields(Kind::Events, &event).is_ok(), valid, "{day}");
        }
    }

    #[test]
    fn organizer_same_day_times_allow_optional_end_without_timezone_conversion() {
        for (start, end, valid) in [
            (None, Some("10:00"), false),
            (Some("00:00"), Some("00:01"), true),
            (Some("02:30"), None, true),
            (Some("23:59"), None, true),
            (Some("23:59"), Some("00:00"), false),
            (Some("09:00"), Some("09:00"), false),
            (Some("09:00"), Some("09:60"), false),
            (Some("9:00"), None, false),
            (Some("09:00:00"), None, false),
            (Some(""), None, false),
        ] {
            let event = json!({
                "title":"Local","date":"2026-03-29","startTime":start,"endTime":end,"details":""
            });
            let result = fields(Kind::Events, &event);
            assert_eq!(result.is_ok(), valid, "{event}");
            if valid {
                assert_eq!(result.unwrap(), event);
            }
        }
    }
}
