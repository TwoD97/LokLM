//! Indexed source passages only. Never interpret source as Markdown or HTML.
use serde_json::Value;

/// Extension mapping from Electron SourceViewer.CODE_LANGS.
pub fn language(path: &str) -> Option<&'static str> {
    let (_, extension) = path.rsplit_once('.')?;
    Some(match extension.to_ascii_lowercase().as_str() {
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "tsx",
        "js" | "mjs" | "cjs" | "jsx" => "javascript",
        "py" => "python",
        "rs" => "rust",
        "go" => "go",
        "java" => "java",
        "kt" | "kts" => "kotlin",
        "scala" => "scala",
        "rb" => "ruby",
        "php" => "php",
        "c" | "h" => "c",
        "cc" | "cpp" | "cxx" | "hpp" | "hh" => "cpp",
        "cs" => "csharp",
        "swift" => "swift",
        "sh" | "bash" | "zsh" => "bash",
        "ps1" => "powershell",
        "sql" => "sql",
        "json" | "jsonc" => "json",
        "yaml" | "yml" => "yaml",
        "toml" => "ini",
        "css" => "css",
        "scss" => "scss",
        "html" | "vue" | "svelte" => "xml",
        "proto" => "protobuf",
        "graphql" | "gql" => "graphql",
        "lua" => "lua",
        "r" => "r",
        "dart" => "dart",
        _ => return None,
    })
}

pub fn cited(source: &Value, chunk: &Value) -> bool {
    super::pdf::same_citation(source, chunk)
}

// No external grammar loading or backtracking. The scanner handles common
// lexical constructs, including incomplete ones at passage boundaries.
fn keywords(lang: &str) -> &'static str {
    match lang {
        "rust" => {
            "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while"
        }
        "python" => {
            "and as assert async await break class continue def del elif else except False finally for from global if import in is lambda match case None nonlocal not or pass raise return True try while with yield"
        }
        "javascript" | "typescript" | "tsx" => {
            "abstract as async await break case catch class const continue default declare delete do else enum export extends false finally for from function get if implements import in instanceof interface keyof let new null of private protected public readonly return set static super switch this throw true try type typeof undefined var void while yield"
        }
        "go" => {
            "break case chan const continue default defer else fallthrough false for func go goto if import interface map nil package range return select struct switch true type var"
        }
        "kotlin" | "scala" | "swift" => {
            "as break case class data def do else enum extension false final for fun func guard if import in interface let match nil null object override package private protocol public return self static struct suspend switch this throw trait true try val var when where while yield"
        }
        "ruby" => {
            "begin break case class def do else elsif end ensure false for if in module next nil or raise rescue return self super then true unless until when while yield"
        }
        "php" => {
            "abstract array as break case catch class const continue default echo else elseif enum extends false final for foreach function if implements interface namespace new null private protected public require return static switch throw trait true try use while"
        }
        "bash" => {
            "case do done elif else esac export fi for function if in local return select then until while"
        }
        "powershell" => {
            "begin break catch class continue do else elseif end enum finally for foreach function if in param process return switch throw trap try until while"
        }
        "sql" => {
            "add all alter and as asc begin between by case commit create database default delete desc distinct drop else end exists false from group having in index inner insert into is join key left like limit not null on or order outer primary references right rollback select set table then true union unique update values when where with"
        }
        "lua" => {
            "and break do else elseif end false for function goto if in local nil not or repeat return then true until while"
        }
        "r" => "break else FALSE for function if in Inf NA NaN next NULL repeat return TRUE while",
        "graphql" => {
            "directive enum extend false fragment implements input interface mutation null on query scalar schema subscription true type union"
        }
        "protobuf" => {
            "enum extensions import map message oneof option optional package repeated required reserved returns rpc service stream syntax"
        }
        "json" | "yaml" | "ini" => "true false null",
        "css" | "scss" => {
            "charset extend font-face import important include keyframes media mixin supports"
        }
        "xml" => "",
        // C, C++, C#, Java and Dart share most control flow and declaration words.
        _ => {
            "abstract async await bool boolean break case catch char class const continue default do double else enum extends extern false final finally float for foreach if implements import include int interface long namespace new null nullptr override package private protected public record return static string struct switch template this throw true try typedef using var virtual void while yield"
        }
    }
}

fn block_end(rest: &str, open: &str, close: &str) -> usize {
    rest[open.len()..]
        .find(close)
        .map_or(rest.len(), |n| open.len() + n + close.len())
}

/// Insert these fragments as text nodes. Bound the number of spans even
/// for minified or machine-generated code.
pub fn tokens<'a>(text: &'a str, lang: &str) -> Vec<(&'static str, &'a str)> {
    if text.len() > 65_536 {
        return vec![("", text)];
    }
    let comment = match lang {
        "python" | "ruby" | "bash" | "powershell" | "r" | "yaml" | "graphql" | "ini" => "#",
        "sql" | "lua" => "--",
        "xml" | "css" => "",
        _ => "//",
    };
    let block = match lang {
        "xml" => ("<!--", "-->"),
        "lua" => ("--[[", "]]"),
        "powershell" => ("<#", "#>"),
        "sql" | "css" => ("/*", "*/"),
        _ if comment == "//" => ("/*", "*/"),
        _ => ("", ""),
    };
    let words = keywords(lang);
    // Many short, unstyled identifiers must not bypass the span budget.
    let mut remaining_words = 2048;
    let insensitive = matches!(lang, "sql" | "powershell" | "php");
    let markup = matches!(lang, "xml" | "tsx");
    let mut tag = false;
    let mut parts = Vec::new();
    let mut plain = 0;
    let mut i = 0;
    while i < text.len() && parts.len() < 512 && remaining_words > 0 {
        let start = i;
        let rest = &text[i..];
        let first = rest.chars().next().unwrap();
        i += first.len_utf8();
        let class = if !block.0.is_empty() && rest.starts_with(block.0) {
            i = start + block_end(rest, block.0, block.1);
            "comment"
        } else if (!comment.is_empty() && rest.starts_with(comment))
            || (lang == "php" && first == '#')
        {
            i = start + rest.find('\n').unwrap_or(rest.len());
            "comment"
        } else if matches!(
            lang,
            "python" | "kotlin" | "scala" | "swift" | "graphql" | "ini" | "dart"
        ) && (rest.starts_with("\"\"\"") || rest.starts_with("\x27\x27\x27"))
        {
            i = start + block_end(rest, &rest[..3], &rest[..3]);
            "string"
        } else if lang == "rust"
            && first == '\''
            && rest
                .chars()
                .nth(1)
                .is_some_and(|c| c.is_alphabetic() || c == '_')
            && rest.chars().nth(2) != Some('\'')
        {
            continue; // Lifetime, not a quoted character.
        } else if matches!(first, '"' | '\'' | '\x60') {
            let mut escaped = false;
            for c in text[i..].chars() {
                i += c.len_utf8();
                if (c == '\n' && first != '\x60') || (!escaped && c == first) {
                    break;
                }
                escaped = c == '\\' && !escaped;
            }
            if matches!(lang, "json" | "yaml") && text[i..].trim_start().starts_with(':') {
                "attribute"
            } else {
                "string"
            }
        } else if markup && matches!(first, '<' | '>') {
            tag = first == '<';
            continue;
        } else if first.is_alphanumeric() || first == '_' {
            i = start
                + rest
                    .find(|c: char| !c.is_alphanumeric() && c != '_')
                    .unwrap_or(rest.len());
            remaining_words -= 1;
            let word = &text[start..i];
            let after = text[i..].trim_start();
            let before = &text[..start];
            if tag && (before.ends_with('<') || before.ends_with("</")) {
                "keyword"
            } else if (tag || lang == "ini") && after.starts_with('=')
                || matches!(lang, "yaml" | "css" | "scss") && after.starts_with(':')
            {
                "attribute"
            } else if first.is_ascii_digit() {
                "number"
            } else if word.len() <= 16
                && words.split_ascii_whitespace().any(|kw| {
                    if insensitive {
                        kw.eq_ignore_ascii_case(word)
                    } else {
                        kw == word
                    }
                })
            {
                "keyword"
            } else if !matches!(lang, "xml" | "json" | "ini" | "yaml")
                && (after.starts_with('(') || (lang == "rust" && after.starts_with("!(")))
            {
                "function"
            } else {
                continue;
            }
        } else {
            continue;
        };
        if start > plain {
            parts.push(("", &text[plain..start]));
        }
        parts.push((class, &text[start..i]));
        plain = i;
    }
    if plain < text.len() {
        parts.push(("", &text[plain..]));
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn code_paths_and_cited_revision() {
        assert_eq!(language("C:\\src\\A.MTS"), Some("typescript"));
        assert_eq!(language("x.vue"), Some("xml"));
        assert_eq!(language("lib.rs.txt"), None);
        let source = json!({"document_id":1,"chunk_id":4,"text":"old"});
        assert!(cited(&source, &source));
        for other in [
            Value::Null,
            json!({"document_id":2,"chunk_id":4,"text":"old"}),
            json!({"document_id":1,"chunk_id":4,"text":"new"}),
        ] {
            assert!(!cited(&source, &other));
        }
    }

    #[test]
    fn language_specific_keywords_and_boundaries() {
        for (language, text, class, token) in [
            ("typescript", "interface X", "keyword", "interface"),
            ("tsx", "<Card x={1}/>", "keyword", "Card"),
            ("xml", "<!-- x -->", "comment", "<!-- x -->"),
            ("xml", "<a href='https://a'>", "attribute", "href"),
            ("sql", "sElEcT 2", "keyword", "sElEcT"),
            ("rust", "&'a str; foo!()", "function", "foo"),
            (
                "python",
                "x = \"\"\"a\nb\"\"\"",
                "string",
                "\"\"\"a\nb\"\"\"",
            ),
            ("lua", "--[[abc\n", "comment", "--[[abc\n"),
            ("powershell", "ForEach ($i)", "keyword", "ForEach"),
            ("json", "{\"a\":1}", "attribute", "\"a\""),
            ("yaml", "key: true", "attribute", "key"),
            ("css", "color: red", "attribute", "color"),
            ("go", "defer f()", "keyword", "defer"),
            ("kotlin", "suspend fun", "keyword", "suspend"),
            ("swift", "guard active", "keyword", "guard"),
            ("scala", "val x = 1", "keyword", "val"),
            ("java", "implements Runnable", "keyword", "implements"),
            ("c", "typedef int", "keyword", "typedef"),
            ("cpp", "namespace demo", "keyword", "namespace"),
            ("csharp", "using Foo", "keyword", "using"),
            ("dart", "await f()", "keyword", "await"),
            ("ruby", "unless x", "keyword", "unless"),
            ("php", "echo 2", "keyword", "echo"),
            ("bash", "then echo", "keyword", "then"),
            ("r", "repeat {", "keyword", "repeat"),
            ("graphql", "fragment F", "keyword", "fragment"),
            ("ini", "debug = false", "attribute", "debug"),
            ("scss", "@mixin x", "keyword", "mixin"),
            ("javascript", "yield data", "keyword", "yield"),
            ("protobuf", "message X", "keyword", "message"),
        ] {
            let parts = tokens(text, language);
            assert!(parts.contains(&(class, token)), "{language}: {parts:?}");
            assert_eq!(parts.into_iter().map(|(_, v)| v).collect::<String>(), text);
        }
    }

    #[test]
    fn color_keeps_exact_code_and_bounds_spans() {
        let source = "fn δοκιμή() { /* 📚 */ let s = \"<script>\"; // test\n}\n";
        let parts = tokens(source, "rust");
        assert!(parts.contains(&("keyword", "fn")));
        assert!(parts.contains(&("string", "\"<script>\"")));
        assert!(parts.contains(&("comment", "// test")));
        for text in [
            source.to_owned(),
            "let a=9;".repeat(900),
            "a".repeat(65_537),
        ] {
            let parts = tokens(&text, "rust");
            assert!(parts.len() <= 514);
            assert_eq!(
                parts
                    .into_iter()
                    .map(|(_, value)| value)
                    .collect::<String>(),
                text
            );
        }
    }
}
