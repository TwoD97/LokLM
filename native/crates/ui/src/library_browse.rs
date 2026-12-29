use serde_json::Value;

pub fn trimmed(value: &str) -> &str {
    // String.prototype.trim includes BOM and excludes NEXT LINE.
    value.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

pub fn pending_search(
    workspace: Option<u64>,
    active: bool,
    busy: bool,
    query: &str,
    submitted: &str,
) -> Option<(u64, String)> {
    let id = workspace?;
    let query = trimmed(query);
    (active && !busy && !query.is_empty() && query != submitted).then(|| (id, query.to_owned()))
}

pub fn matches_browse(doc: &Value, status: &str, after: Option<i64>) -> bool {
    let actual = doc["status"].as_str().unwrap_or_default();
    let matches = match status {
        "" => true,
        "indexing" => matches!(actual, "pending" | "indexing" | "reembedding"),
        filter => actual == filter,
    };
    matches && after.is_none_or(|limit| doc["added_at"].as_i64().is_some_and(|date| date >= limit))
}

pub fn matches_group(options: &Value, filter: &str) -> bool {
    match filter {
        "all" => true,
        "unfiled" => options["folder"].is_null(),
        "pinned" => options["pinned"] == true,
        tag if tag.starts_with("tag:") => options["tags"]
            .as_array()
            .is_some_and(|tags| tags.iter().any(|value| value == &tag[4..])),
        folder => folder
            .parse::<i64>()
            .is_ok_and(|id| options["folder"] == id),
    }
}

pub fn valid_group(org: &Value, filter: &str) -> bool {
    match filter {
        "all" | "unfiled" | "pinned" => true,
        tag if tag.starts_with("tag:") => org["documents"]
            .as_array()
            .is_some_and(|docs| docs.iter().any(|row| matches_group(row, tag))),
        folder => folder.parse::<i64>().is_ok_and(|id| {
            org["folders"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|row| row["id"] == id))
        }),
    }
}

pub fn view_mode(value: &str) -> &'static str {
    match value {
        "folders" | "folder" => "folder",
        "tree" | "location" => "location",
        _ => "list",
    }
}

pub fn sort_order(value: &str) -> &'static str {
    match value {
        "filename" => "filename",
        "added" => "added",
        _ => "relevance",
    }
}

pub fn workspace_choices(
    workspaces: &[Value],
    compare: impl Fn(&str, &str) -> std::cmp::Ordering,
) -> Vec<Value> {
    // Sort only the menu. Manifest order still breaks ties during vault startup.
    let mut entries = workspaces.to_vec();
    entries.sort_by(|left, right| {
        compare(
            left["name"].as_str().unwrap_or_default(),
            right["name"].as_str().unwrap_or_default(),
        )
    });
    entries
}

// Electron src/shared/docType.ts gives recognized extensions precedence over MIME.
pub fn kind(doc: &Value) -> &'static str {
    let path = doc["source_path"].as_str().unwrap_or_default();
    let extension = path
        .rsplit(['/', '\\'])
        .next()
        .and_then(|file| file.rsplit_once('.'))
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "tif" | "tiff" | "bmp" | "gif" => "Image",
        "pdf" => "PDF",
        "docx" => "DOCX",
        "md" | "markdown" => "Markdown",
        "txt" | "rst" => "Text",
        "json" | "yaml" | "yml" | "toml" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "py"
        | "go" | "rs" | "java" | "kt" | "c" | "h" | "cpp" | "hpp" | "cs" | "rb" | "php"
        | "swift" | "sh" | "html" | "css" | "scss" | "sql" | "xml" => "Code",
        _ => match doc["mime_type"].as_str() {
            Some("application/pdf") => "PDF",
            Some("text/markdown") => "Markdown",
            Some(mime) if mime.starts_with("image/") => "Image",
            Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document") => {
                "DOCX"
            }
            _ => "Text",
        },
    }
}

pub fn matches_size(bytes: Option<u64>, size: &str) -> bool {
    match size {
        "small" => bytes.is_some_and(|n| n <= 1_000_000),
        "medium" => bytes.is_some_and(|n| (1_000_000..=10_000_000).contains(&n)),
        "large" => bytes.is_some_and(|n| n >= 10_000_000),
        _ => true,
    }
}

pub fn matches_filters(doc: &Value, types: &std::collections::BTreeSet<&str>, size: &str) -> bool {
    (types.is_empty() || types.contains(kind(doc))) && matches_size(doc["byte_size"].as_u64(), size)
}

pub fn format_bytes(bytes: u64, german: bool) -> String {
    for (unit, scale) in [("GB", 1_000_000_000), ("MB", 1_000_000), ("kB", 1_000)] {
        if bytes >= scale {
            let text = format!("{:.1} {unit}", bytes as f64 / scale as f64);
            return if german { text.replace('.', ",") } else { text };
        }
    }
    format!("{bytes} B")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pending_search_tracks_edits_submit_busy_navigation_and_workspace_identity() {
        let pending = pending_search(Some(1), true, false, " violet ", "");
        assert_eq!(pending, Some((1, "violet".into())));
        assert_ne!(pending, pending_search(Some(1), true, false, "blue", ""));
        assert_ne!(pending, pending_search(Some(2), true, false, "violet", ""));
        assert_eq!(pending_search(None, true, false, "violet", ""), None);
        assert_eq!(pending_search(Some(1), false, false, "violet", ""), None);
        assert_eq!(pending_search(Some(1), true, true, "violet", ""), None);
        assert_eq!(
            pending_search(Some(1), true, false, " violet ", "violet"),
            None
        );
        assert_eq!(pending_search(Some(1), true, false, "  ", "violet"), None);
    }

    #[test]
    fn browse_status_and_date_intersect_without_changing_search_scope() {
        let types = std::collections::BTreeSet::from(["PDF"]);
        for state in ["ready", "pending", "indexing", "reembedding", "failed"] {
            let doc = json!({"source_path":"a.pdf","byte_size":1,"added_at":42,"status":state});
            assert!(matches_filters(&doc, &types, "small"));
            assert!(matches_browse(&doc, "", Some(42)));
            assert!(!matches_browse(&doc, "", Some(43)));
            assert_eq!(
                matches_browse(&doc, "indexing", None),
                !matches!(state, "ready" | "failed")
            );
            assert_eq!(matches_browse(&doc, "failed", None), state == "failed");
        }
        assert!(!matches_browse(&Value::Null, "", Some(0)));
        assert_eq!(trimmed("\u{feff}  \u{85}\t"), "\u{85}");
    }

    #[test]
    fn vanished_tags_and_folders_reset_but_empty_groups_remain_selectable() {
        let row = json!({"folder":4,"pinned":true,"tags":["a:b","pinned"]});
        let org = json!({"folders":[{"id":4},{"id":5}],"documents":[row.clone()]});
        for group in ["4", "pinned", "tag:a:b", "tag:pinned"] {
            assert!(matches_group(&row, group));
            assert!(valid_group(&org, group));
        }
        assert!(valid_group(&org, "5"));
        assert!(!matches_group(&row, "5"));
        assert!(!matches_group(&row, "unfiled"));
        assert!(matches_group(&Value::Null, "unfiled"));
        for group in ["4", "tag:a:b"] {
            assert!(!valid_group(&json!({"folders":[],"documents":[]}), group));
        }
        assert!(valid_group(&Value::Null, "pinned"));
    }

    #[test]
    fn legacy_and_invalid_preferences_are_bounded() {
        assert_eq!(view_mode("tree"), "location");
        assert_eq!(view_mode("folders"), "folder");
        assert_eq!(view_mode("unknown"), "list");
        assert_eq!(sort_order("filename"), "filename");
        assert_eq!(sort_order("added"), "added");
        assert_eq!(sort_order("unknown"), "relevance");
    }

    #[test]
    fn workspace_names_use_the_supplied_collation_without_reordering_the_manifest() {
        let entries = [
            json!({"id":1, "name":"Research 10", "createdAt":7}),
            json!({"id":2, "name":"Research 2", "createdAt":2}),
            json!({"id":3, "name":"Research 02", "createdAt":3}),
        ];
        let number = |name: &str| {
            name.split_whitespace()
                .last()
                .unwrap()
                .parse::<u32>()
                .unwrap()
        };
        let choices = workspace_choices(&entries, |a, b| number(a).cmp(&number(b)));
        assert_eq!(
            choices,
            [entries[1].clone(), entries[2].clone(), entries[0].clone()]
        );
        assert_eq!(entries[0]["id"], 1);
    }

    #[test]
    fn extension_precedence_and_mime_fallback() {
        assert_eq!(
            kind(&json!({"source_path":"foo.TSX","mime_type":"application/pdf"})),
            "Code"
        );
        assert_eq!(
            kind(&json!({"source_path":"foo.md\\file","mime_type":"application/pdf"})),
            "PDF"
        );
        assert_eq!(kind(&json!({"source_path":"readme.MARKDOWN"})), "Markdown");
    }

    #[test]
    fn multi_type_filter_intersects_size_for_browse_and_search() {
        let types = std::collections::BTreeSet::from(["PDF", "Markdown"]);
        for name in ["file.pdf", "foo.MD"] {
            assert!(matches_filters(
                &json!({"source_path":name,"byte_size":2}),
                &types,
                "small"
            ));
            assert!(!matches_filters(
                &json!({"source_path":name,"byte_size":2}),
                &types,
                "large"
            ));
        }
        assert!(!matches_filters(
            &json!({"source_path":"foo.rs","byte_size":2}),
            &types,
            "small"
        ));
    }

    #[test]
    fn decimal_size_bounds_are_inclusive_and_exclude_unknowns() {
        assert!(matches_size(None, ""));
        assert!(!matches_size(None, "small"));
        assert!(matches_size(Some(1_000_000), "small"));
        assert!(matches_size(Some(1_000_000), "medium"));
        assert!(matches_size(Some(10_000_000), "medium"));
        assert!(matches_size(Some(10_000_000), "large"));
        assert!(!matches_size(Some(10_000_001), "medium"));
        assert_eq!(format_bytes(1_000_000, false), "1.0 MB");
        assert_eq!(format_bytes(1_500_000, true), "1,5 MB");
    }
}
