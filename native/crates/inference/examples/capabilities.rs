//! Print build capabilities without accessing a model, device or user data.
fn main() {
    println!(
        "{}",
        serde_json::to_string_pretty(&loklm_inference::capabilities::build_capabilities())
            .expect("Fixed capability schema is JSON")
    );
}
