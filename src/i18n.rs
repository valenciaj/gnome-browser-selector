//! Translations.
//!
//! Messages are written in English in the code with [`tr!`]; translations
//! live in gettext `.po` catalogues under `po/`, embedded in the binary at
//! build time (nothing to install). The language is chosen like the rest
//! of GNOME: `LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG`.

use std::collections::HashMap;
use std::sync::OnceLock;

/// Available catalogues: (language code, .po contents).
const CATALOGUES: &[(&str, &str)] = &[("es", include_str!("../po/es.po"))];

static CATALOGUE: OnceLock<HashMap<String, String>> = OnceLock::new();

/// Translates `msgid` into the user's language (English if there is no
/// translation).
pub fn tr(msgid: &str) -> &str {
    let catalogue = CATALOGUE.get_or_init(|| {
        language_from(gtk::glib::language_names().iter().map(|s| s.as_str()))
            .and_then(|lang| CATALOGUES.iter().find(|(l, _)| *l == lang))
            .map(|(_, po)| parse_po(po))
            .unwrap_or_default()
    });
    catalogue.get(msgid).map_or(msgid, String::as_str)
}

/// Translates a message and fills `{name}` placeholders.
///
/// ```ignore
/// tr!("Close")
/// tr!("Remember for {host}", host = h)
/// ```
#[macro_export]
macro_rules! tr {
    ($msg:literal) => {
        $crate::i18n::tr($msg)
    };
    ($msg:literal, $($name:ident = $value:expr),+ $(,)?) => {{
        let mut s = $crate::i18n::tr($msg).to_string();
        $( s = s.replace(concat!("{", stringify!($name), "}"), &$value.to_string()); )+
        s
    }};
}

/// First supported language in the user's preference list. English (or
/// `C`) before any supported language means "no translation".
fn language_from<'a>(names: impl Iterator<Item = &'a str>) -> Option<&'static str> {
    for name in names {
        let lang = name.split(['_', '.', '@']).next().unwrap_or("");
        if lang == "en" || lang == "C" || lang == "POSIX" {
            return None;
        }
        if let Some((code, _)) = CATALOGUES.iter().find(|(code, _)| *code == lang) {
            return Some(code);
        }
    }
    None
}

/// Minimal `.po` parser: entries are blank-line separated blocks with a
/// `msgid` and a `msgstr` (each possibly continued on following lines).
/// Skips the header, untranslated and fuzzy entries.
pub fn parse_po(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for block in text.split("\n\n") {
        let (mut id, mut msg, mut fuzzy, mut in_msgstr) = (String::new(), String::new(), false, false);
        for line in block.lines().map(str::trim) {
            if let Some(flags) = line.strip_prefix("#,") {
                fuzzy |= flags.contains("fuzzy");
            } else if line.starts_with('#') {
                continue;
            } else if let Some(rest) = line.strip_prefix("msgid ") {
                id = unquote(rest);
                in_msgstr = false;
            } else if let Some(rest) = line.strip_prefix("msgstr ") {
                msg = unquote(rest);
                in_msgstr = true;
            } else if line.starts_with('"') {
                if in_msgstr { &mut msg } else { &mut id }.push_str(&unquote(line));
            }
        }
        if !id.is_empty() && !msg.is_empty() && !fuzzy {
            out.insert(id, msg);
        }
    }
    out
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    let s = s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(s);
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn picks_language() {
        let pick = |names: &[&str]| language_from(names.iter().copied());
        assert_eq!(pick(&["es_ES.UTF-8", "es_ES", "es", "C"]), Some("es"));
        assert_eq!(pick(&["en_US.UTF-8", "en", "C"]), None);
        assert_eq!(pick(&["C.UTF-8", "C"]), None);
        // LANGUAGE=fr:es → no French catalogue, Spanish next.
        assert_eq!(pick(&["fr", "es", "C"]), Some("es"));
        // LANGUAGE=en:es → English wins.
        assert_eq!(pick(&["en", "es", "C"]), None);
    }

    #[test]
    fn parses_po() {
        let po = r#"
# comment
msgid ""
msgstr ""
"Content-Type: text/plain; charset=UTF-8\n"

msgid "Open"
msgstr "Abrir"

#, fuzzy
msgid "Fuzzy"
msgstr "Difuso"

msgid "Untranslated"
msgstr ""

#: src/x.rs
msgid ""
"Long "
"message with \"quotes\""
msgstr "Mensaje "
"largo con \"comillas\"\n"
"#;
        let map = parse_po(po);
        assert_eq!(map.get("Open").map(String::as_str), Some("Abrir"));
        assert_eq!(
            map.get("Long message with \"quotes\"").map(String::as_str),
            Some("Mensaje largo con \"comillas\"\n")
        );
        assert!(!map.contains_key("Fuzzy"));
        assert!(!map.contains_key("Untranslated"));
        assert!(!map.contains_key(""));
        assert_eq!(map.len(), 2);
    }

    /// Every `tr!("…")` in the sources (plus the CLI help texts) has a
    /// Spanish translation with the same placeholders, and the catalogue
    /// has no leftovers.
    #[test]
    fn spanish_catalogue_is_complete() {
        let catalogue = parse_po(CATALOGUES[0].1);
        let mut used: BTreeSet<String> = source_msgids();
        used.extend(crate::cli_help_msgids());

        let missing: Vec<_> = used.iter().filter(|m| !catalogue.contains_key(*m)).collect();
        assert!(missing.is_empty(), "missing in po/es.po:\n{missing:#?}");
        let unused: Vec<_> = catalogue.keys().filter(|m| !used.contains(*m)).collect();
        assert!(unused.is_empty(), "unused in po/es.po:\n{unused:#?}");
        for (id, msg) in &catalogue {
            assert_eq!(placeholders(id), placeholders(msg), "placeholders differ for {id:?}");
        }
    }

    fn placeholders(s: &str) -> BTreeSet<String> {
        let re = regex::Regex::new(r"\{([a-z_]+)\}").unwrap();
        re.captures_iter(s).map(|c| c[1].to_string()).collect()
    }

    /// Extracts the string literal of every `tr!(` in `src/`.
    fn source_msgids() -> BTreeSet<String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut out = BTreeSet::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let src = std::fs::read_to_string(&path).unwrap();
            for (pos, _) in src.match_indices("tr!(") {
                // Whole word only (not `include_str!(` or a "tr!(" literal).
                if src[..pos].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '"')
                {
                    continue;
                }
                // Skip comments (doc examples) and the macro definition.
                let line_start = src[..pos].rfind('\n').map_or(0, |i| i + 1);
                if src[line_start..pos].trim_start().starts_with("//") {
                    continue;
                }
                let after = src[pos + 4..].trim_start();
                if after.starts_with('"')
                    && let Some(lit) = rust_string_literal(after)
                {
                    out.insert(lit);
                }
            }
        }
        out
    }

    /// Parses a Rust string literal at the start of `s`, applying escapes
    /// (including backslash-newline continuation).
    fn rust_string_literal(s: &str) -> Option<String> {
        let mut chars = s.strip_prefix('"')?.chars().peekable();
        let mut out = String::new();
        while let Some(c) = chars.next() {
            match c {
                '"' => return Some(out),
                '\\' => match chars.next()? {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    '\n' => {
                        while chars.peek().is_some_and(|c| c.is_whitespace()) {
                            chars.next();
                        }
                    }
                    other => out.push(other),
                },
                c => out.push(c),
            }
        }
        None
    }
}
