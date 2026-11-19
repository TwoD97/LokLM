// LokLM Windows FILE-bridge build policy, independently testable without Cargo.
pub fn validate(
    static_crt: bool,
    shared: bool,
    profile: &str,
    target_features: &str,
    runtime_override: Option<&str>,
    flags: &[String],
) -> Result<(), &'static str> {
    if static_crt || shared || target_features.split(',').any(|f| f == "crt-static") {
        return Err("LokLM FILE bridge requires static llama libraries and dynamic MSVC CRT");
    }
    if !["release", "relwithdebinfo"].contains(&profile.to_ascii_lowercase().as_str()) {
        return Err("LokLM FILE bridge requires Release or RelWithDebInfo native profile");
    }
    if runtime_override.is_some_and(|r| r != "MultiThreadedDLL") {
        return Err("Unsupported MSVC runtime override for LokLM FILE bridge");
    }
    for value in flags {
        for arg in value.split_whitespace() {
            let arg = arg.trim_matches('"').to_ascii_uppercase();
            if ["/MT", "-MT", "/MTD", "-MTD", "/MDD", "-MDD"].contains(&arg.as_str())
                || arg.contains("_DEBUG")
                || arg.contains("_CRT_GLOBAL_STATE_ISOLATION")
            {
                return Err("Unsupported CRT/compiler flags for LokLM FILE bridge");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate;
    #[test]
    fn accepted_profile_never_implies_static_or_debug_crt() {
        for p in ["Release", "RelWithDebInfo"] {
            assert!(validate(false, false, p, "sse2", None, &["/MD /Z7".into()]).is_ok());
        }
        assert!(validate(true, false, "Release", "", None, &[]).is_err());
        assert!(validate(false, true, "Release", "", None, &[]).is_err());
        assert!(validate(false, false, "Debug", "", None, &[]).is_err());
        assert!(validate(false, false, "Release", "sse2,crt-static", None, &[]).is_err());
        assert!(validate(
            false,
            false,
            "Release",
            "",
            Some("MultiThreadedDebugDLL"),
            &[]
        )
        .is_err());
        for f in [
            "/MDd",
            "-MT",
            "/MTd",
            "/D_DEBUG",
            "-D_CRT_GLOBAL_STATE_ISOLATION",
        ] {
            assert!(validate(false, false, "Release", "", None, &[f.into()]).is_err());
        }
    }
}
