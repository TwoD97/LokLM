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

fn observations() -> Vec<serde_json::Value> {
    corpus().into_iter().map(|input| {
        let value_yaml = serde_saphyr::to_string(&input).expect("serialize synthetic string");
        let decoded: String = serde_saphyr::from_str(&value_yaml).expect("string round trip");
        assert_eq!(decoded, input);
        // A typed String destination can coerce scalars; also prove emitted YAML
        // decodes as a JSON string rather than losing its scalar type.
        let typed: serde_json::Value = serde_saphyr::from_str(&value_yaml).expect("typed scalar");
        assert_eq!(typed, serde_json::Value::String(input.clone()));
        let keyed = BTreeMap::from([(input.clone(), "synthetic".to_owned())]);
        let key_yaml = serde_saphyr::to_string(&keyed).expect("serialize synthetic key");
        let decoded_key: BTreeMap<String, String> = serde_saphyr::from_str(&key_yaml).expect("key round trip");
        assert_eq!(decoded_key, keyed);
        serde_json::json!({"input":input,"value_yaml":value_yaml,"key_yaml":key_yaml,"typed":typed})
    }).collect()
}

fn main() {
    println!("{}", serde_json::to_string(&observations()).unwrap());
}

#[cfg(test)]
mod tests {
    #[test]
    fn corpus_round_trips_and_preserves_scalar_types() {
        assert!(super::observations().len() > 140);
    }
}
