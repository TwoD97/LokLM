//! Shared source for separate baseline/patched dependency roots. No GPU/model.
use std::collections::BTreeMap;

fn corpus() -> Vec<String> {
    let mut values: Vec<String> = [
        "",
        "0",
        "-0",
        "+0",
        "001",
        "-123",
        "0xFF",
        "0o77",
        "0b101",
        "0x_",
        "1_000",
        "_10",
        "10_",
        "1__2",
        "1.",
        ".5",
        "1.25",
        "1e9",
        "-1.2e-9",
        "1e99999999",
        ".inf",
        "-.inf",
        "+inf",
        "NaN",
        ".NaN",
        "null",
        "~",
        "true",
        "false",
        "YES",
        "On",
        "off",
        "n",
        "１２３",
        "١٢٣",
        "Grüße 🦀",
        "a: b",
        "# comment",
        "colon:",
        " leading",
        "trailing ",
        "line\nbreak",
        "tab\tcontrol",
        "nul\0byte",
        "<think>literal</think>",
        "[1,2]",
        "1e",
        "--1",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    values.push("9".repeat(200));
    values.extend((32u8..=126).map(|b| char::from(b).to_string()));
    values
}

fn outcome<T, E: std::fmt::Display>(
    result: &Result<T, E>,
    encode: impl FnOnce(&T) -> serde_json::Value,
) -> serde_json::Value {
    match result {
        Ok(value) => serde_json::json!({"status":"ok", "value":encode(value)}),
        Err(error) => serde_json::json!({"status":"error", "error":error.to_string()}),
    }
}

fn observations() -> Vec<serde_json::Value> {
    corpus()
        .into_iter()
        .map(|input| {
            let value_yaml = serde_saphyr::to_string(&input);
            let blocked = serde_json::json!({
                "status":"not_attempted", "reason":"serialization_failed"
            });
            // Observe both destinations independently: String may coerce a scalar
            // even when Value exposes a loss of its original string type.
            let (string_roundtrip, typed, string_preserved, scalar_type_preserved) =
                match &value_yaml {
                    Ok(yaml) => {
                        let decoded = serde_saphyr::from_str::<String>(yaml);
                        let typed = serde_saphyr::from_str::<serde_json::Value>(yaml);
                        let string_preserved = decoded.as_ref().is_ok_and(|v| v == &input);
                        let scalar_type_preserved = typed
                            .as_ref()
                            .is_ok_and(|v| v == &serde_json::Value::String(input.clone()));
                        (
                            outcome(&decoded, |v| serde_json::json!(v)),
                            outcome(&typed, Clone::clone),
                            string_preserved,
                            scalar_type_preserved,
                        )
                    }
                    Err(_) => (blocked.clone(), blocked.clone(), false, false),
                };

            // A value error must not suppress the independent key round trip.
            let keyed = BTreeMap::from([(input.clone(), "synthetic".to_owned())]);
            let key_yaml = serde_saphyr::to_string(&keyed);
            let (key_roundtrip, key_preserved) = match &key_yaml {
                Ok(yaml) => {
                    let decoded = serde_saphyr::from_str::<BTreeMap<String, String>>(yaml);
                    let preserved = decoded.as_ref().is_ok_and(|v| v == &keyed);
                    (outcome(&decoded, |v| serde_json::json!(v)), preserved)
                }
                Err(_) => (blocked, false),
            };
            serde_json::json!({
                "input":input,
                "value_yaml":outcome(&value_yaml, |v| serde_json::json!(v)),
                "string_roundtrip":string_roundtrip,
                "typed":typed,
                "key_yaml":outcome(&key_yaml, |v| serde_json::json!(v)),
                "key_roundtrip":key_roundtrip,
                "string_roundtrip_preserved":string_preserved,
                "scalar_type_preserved":scalar_type_preserved,
                "key_roundtrip_preserved":key_preserved,
            })
        })
        .collect()
}

fn assert_fidelity(rows: &[serde_json::Value]) {
    assert!(rows.len() > 140, "Missing or incomplete synthetic corpus");
    // Collect every failure after observing the entire corpus. This remains a
    // hard acceptance failure, including the known baseline _10 type mismatch.
    let failures: Vec<_> = rows
        .iter()
        .filter(|row| {
            [
                "string_roundtrip_preserved",
                "scalar_type_preserved",
                "key_roundtrip_preserved",
            ]
            .iter()
            .any(|field| row[*field] != serde_json::Value::Bool(true))
        })
        .collect();
    assert!(failures.is_empty(), "String fidelity failures: {failures:#?}");
}

fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let observe_only = arguments.len() == 1 && arguments[0] == "--observe";
    if !arguments.is_empty() && !observe_only {
        eprintln!("Usage: quoting-corpus [--observe]");
        std::process::exit(2);
    }
    let rows = observations();
    if !observe_only {
        assert_fidelity(&rows);
    }
    // --observe is diagnostic capture, not a scalar-preservation acceptance.
    println!("{}", serde_json::to_string(&rows).unwrap());
}

#[cfg(test)]
mod tests {
    #[test]
    fn corpus_round_trips_and_preserves_scalar_types() {
        super::assert_fidelity(&super::observations());
    }
}
