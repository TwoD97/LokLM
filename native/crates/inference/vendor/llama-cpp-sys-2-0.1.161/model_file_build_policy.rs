// LokLM Windows FILE-bridge build policy, independently testable without Cargo.
pub fn guarded_definition(key: &str, value: &str, forced_include: &str) -> String {
    // Covers generic flags, per-profile flags and initialization flags. Do not
    // reinterpret compiler paths, linker flags or other unrelated CMake values.
    if ["CMAKE_C_FLAGS", "CMAKE_CXX_FLAGS"].iter().any(|prefix| {
        key == *prefix
            || key
                .strip_prefix(*prefix)
                .is_some_and(|tail| tail.starts_with('_'))
    }) {
        format!("{value} {forced_include}")
    } else {
        value.to_owned()
    }
}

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
    use super::{guarded_definition, validate};
    #[test]
    fn explicit_c_and_cpp_flags_cannot_discard_forced_guard() {
        let guard = "/FI\"C:/synthetic space/model_file_crt.h\"";
        for key in [
            "CMAKE_C_FLAGS",
            "CMAKE_CXX_FLAGS",
            "CMAKE_C_FLAGS_RELWITHDEBINFO",
            "CMAKE_CXX_FLAGS_RELEASE",
            "CMAKE_C_FLAGS_INIT",
        ] {
            assert_eq!(
                guarded_definition(key, "/MD /O2", guard),
                format!("/MD /O2 {guard}")
            );
            assert_eq!(guarded_definition(key, "", guard), format!(" {guard}"));
        }
        for key in [
            "CMAKE_C_COMPILER",
            "CMAKE_CXX_COMPILER",
            "CMAKE_EXE_LINKER_FLAGS",
        ] {
            assert_eq!(guarded_definition(key, "unchanged", guard), "unchanged");
        }
        assert_eq!(
            guarded_definition("CMAKE_C_FLAGSNOT_A_FLAG", "unchanged", guard),
            "unchanged"
        );
    }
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
