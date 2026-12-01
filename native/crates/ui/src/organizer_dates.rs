//! Same local-noon Date operations as the original organizerDates.ts.
use super::*;

pub fn key(date: &js_sys::Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.get_full_year(),
        date.get_month() + 1,
        date.get_date()
    )
}
pub fn local(value: &str) -> Option<js_sys::Date> {
    let fields = value.split('-').collect::<Vec<_>>();
    if fields.len() != 3 {
        return None;
    }
    let year = fields[0].parse::<u32>().ok()?;
    let month = fields[1].parse::<i32>().ok()?;
    let day = fields[2].parse::<i32>().ok()?;
    let date = js_sys::Date::new(&JsValue::from_f64(0.0));
    date.set_full_year_with_month_date(year, month - 1, day);
    date.set_hours(12);
    date.set_minutes(0);
    date.set_seconds(0);
    date.set_milliseconds(0);
    Some(date)
}
pub fn valid(value: &str) -> bool {
    value.len() == 10
        && value.as_bytes()[..4] != *b"0000"
        && local(value).is_some_and(|date| key(&date) == value)
}
pub fn move_day(value: &str, offset: i32) -> String {
    let Some(date) = local(value) else {
        return String::new();
    };
    date.set_full_year_with_month_date(
        date.get_full_year(),
        date.get_month() as i32,
        date.get_date() as i32 + offset,
    );
    key(&date)
}
pub fn move_month(month: &str, offset: i32) -> String {
    let Some(date) = local(&format!("{month}-01")) else {
        return String::new();
    };
    date.set_full_year_with_month_date(date.get_full_year(), date.get_month() as i32 + offset, 1);
    key(&date).chars().take(7).collect()
}
pub fn days(month: &str, first_weekday: u32) -> Vec<String> {
    let first = format!("{month}-01");
    let Some(date) = local(&first) else {
        return vec![];
    };
    let offset = (date.get_day() as i32 - first_weekday as i32 + 7) % 7;
    (0..42).map(|i| move_day(&first, i - offset)).collect()
}
pub fn label(value: &str, locale: &str, options: Value) -> String {
    let Some(date) = local(value) else {
        return value.into();
    };
    let options = options
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .unwrap_or(JsValue::UNDEFINED);
    date.to_locale_date_string(locale, &options).into()
}
