//! User configuration (`~/.config/gnome-browser-selector/config.toml`).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

pub const APP_ID: &str = "es.valenciaj.BrowserSelector";
pub const APP_DIR: &str = "gnome-browser-selector";

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub general: General,
    /// Overrides for detected entries. Entries listed here are shown first,
    /// in this order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<EntryOverride>,
    /// User-defined instances (isolated data dirs, extra arguments…).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub instances: Vec<InstanceConfig>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<RuleConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
#[derive(Default)]
pub struct General {
    /// Strip tracking parameters automatically before opening.
    pub strip_tracking: bool,
    /// Pre-tick "remember for this domain" in the selector.
    pub remember_by_default: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EntryOverride {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct InstanceConfig {
    /// Identifier used by rules and `--browser`.
    pub id: String,
    pub label: String,
    /// Browser (desktop id without `.desktop`, as shown by `--list`).
    pub browser: String,
    /// Isolated data directory (`--user-data-dir` / Firefox `--profile`).
    /// `~` is expanded. Created if missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_dir: Option<String>,
    /// Chromium profile directory (`--profile-directory`) or Firefox
    /// profile name (`-P`) inside the browser's normal data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// Extra arguments passed before the URL.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RuleKind {
    /// Host pattern with wildcards.
    #[default]
    Domain,
    /// URL prefix, respecting path segments.
    Prefix,
    /// Regular expression over the whole URL.
    Regex,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OpenIn {
    /// Whatever the browser does by default (usually a new tab).
    #[default]
    Default,
    Tab,
    Window,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RuleConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub kind: RuleKind,
    pub pattern: String,
    /// Entry id (see `--list`).
    pub entry: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
    #[serde(default, skip_serializing_if = "is_default_open_in")]
    pub open_in: OpenIn,
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub enabled: bool,
}

fn yes() -> bool {
    true
}
fn is_true(b: &bool) -> bool {
    *b
}
fn is_default_open_in(o: &OpenIn) -> bool {
    *o == OpenIn::Default
}

pub fn config_dir() -> PathBuf {
    gtk::glib::user_config_dir().join(APP_DIR)
}

pub fn config_path() -> PathBuf {
    if let Some(p) = std::env::var_os("GNOME_BROWSER_SELECTOR_CONFIG") {
        return PathBuf::from(p);
    }
    config_dir().join("config.toml")
}

/// Expands a leading `~` to the home directory.
pub fn expand_tilde(p: &str) -> PathBuf {
    if p == "~" {
        return gtk::glib::home_dir();
    }
    match p.strip_prefix("~/") {
        Some(rest) => gtk::glib::home_dir().join(rest),
        None => PathBuf::from(p),
    }
}

impl Config {
    /// Loads the configuration; a missing file yields the default config.
    pub fn load_from(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(s) => toml::from_str(&s).with_context(|| tr!("error in {path}", path = path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e).with_context(|| tr!("could not read {path}", path = path.display())),
        }
    }

    pub fn load() -> Result<Self> {
        Self::load_from(&config_path())
    }
}

/// Appends a rule to the config file, keeping the user's comments and
/// formatting intact.
pub fn append_rule_to(path: &Path, rule: &RuleConfig) -> Result<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e).with_context(|| tr!("could not read {path}", path = path.display())),
    };
    let mut doc: toml_edit::DocumentMut =
        text.parse().with_context(|| tr!("error in {path}", path = path.display()))?;

    let serialized: toml_edit::DocumentMut = toml::to_string(rule)?.parse()?;
    let table = serialized.as_table().clone();

    let rules = doc.entry("rules").or_insert_with(|| toml_edit::Item::ArrayOfTables(Default::default()));
    let rules =
        rules.as_array_of_tables_mut().context(tr!("\"rules\" must be an array of tables ([[rules]])"))?;
    rules.push(table);

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    write_atomic(path, doc.to_string().as_bytes())
}

/// Writes the whole configuration, preserving what can be preserved of the
/// existing file: comments at the top, the `[general]` table's layout and
/// the comment block above each list (`[[entries]]`, `[[instances]]`,
/// `[[rules]]`). Comments *inside* list items are lost.
pub fn save_to(path: &Path, config: &Config) -> Result<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e).with_context(|| tr!("could not read {path}", path = path.display())),
    };
    let mut doc: toml_edit::DocumentMut = text.parse().unwrap_or_default();
    let fresh: toml_edit::DocumentMut = toml::to_string(config)?.parse()?;

    // [general]: update key by key.
    if let Some(new_general) = fresh.get("general").and_then(|g| g.as_table()) {
        match doc.get_mut("general").and_then(|g| g.as_table_mut()) {
            Some(general) => {
                for (k, v) in new_general.iter() {
                    match general.get_mut(k).and_then(|i| i.as_value_mut()) {
                        // Keep the value's surrounding decor (trailing comments).
                        Some(old) => {
                            let decor = old.decor().clone();
                            *old = v.as_value().cloned().unwrap_or_else(|| old.clone());
                            *old.decor_mut() = decor;
                        }
                        None => {
                            general.insert(k, v.clone());
                        }
                    }
                }
            }
            None => {
                doc.insert("general", toml_edit::Item::Table(new_general.clone()));
            }
        }
    }

    for key in ["entries", "instances", "rules"] {
        let old_prefix = doc
            .get(key)
            .and_then(|i| i.as_array_of_tables())
            .and_then(|a| a.get(0))
            .and_then(|t| t.decor().prefix().cloned());
        match fresh.get(key).and_then(|i| i.as_array_of_tables()) {
            Some(new) => {
                let mut new = new.clone();
                if let (Some(prefix), Some(first)) = (old_prefix, new.get_mut(0)) {
                    first.decor_mut().set_prefix(prefix);
                }
                doc.insert(key, toml_edit::Item::ArrayOfTables(new));
            }
            None => {
                doc.remove(key);
            }
        }
    }

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    write_atomic(path, doc.to_string().as_bytes())
}

pub fn append_rule(rule: &RuleConfig) -> Result<()> {
    append_rule_to(&config_path(), rule)
}

fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_example() {
        let cfg: Config = toml::from_str(
            r#"
            [general]
            strip_tracking = true

            [[entries]]
            id = "google-chrome/Profile 1"
            label = "Personal"

            [[entries]]
            id = "opera"
            hidden = true

            [[instances]]
            id = "chrome-pruebas"
            label = "Chrome (pruebas)"
            browser = "google-chrome"
            data_dir = "~/.local/share/gnome-browser-selector/instances/pruebas"

            [[rules]]
            pattern = "*.valenciaj.example"
            entry = "google-chrome/Profile 1"

            [[rules]]
            kind = "regex"
            pattern = "^https://github\\.com/valenciaj-labs/"
            entry = "firefox/default-release"
            private = true
            open_in = "window"
            enabled = false
            "#,
        )
        .unwrap();
        assert!(cfg.general.strip_tracking);
        assert_eq!(cfg.entries.len(), 2);
        assert!(cfg.entries[1].hidden);
        assert_eq!(cfg.instances[0].browser, "google-chrome");
        assert_eq!(cfg.rules[0].kind, RuleKind::Domain);
        assert!(cfg.rules[0].enabled);
        assert_eq!(cfg.rules[1].kind, RuleKind::Regex);
        assert_eq!(cfg.rules[1].open_in, OpenIn::Window);
        assert!(!cfg.rules[1].enabled);
    }

    #[test]
    fn rejects_unknown_keys() {
        assert!(toml::from_str::<Config>("[[rules]]\npatern = \"x\"\nentry = \"y\"").is_err());
    }

    #[test]
    fn missing_file_is_default() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = Config::load_from(&dir.path().join("nope.toml")).unwrap();
        assert_eq!(cfg, Config::default());
    }

    #[test]
    fn save_roundtrip_keeps_comments() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(
            &path,
            "# cabecera\n\n[general]\n# sobre rastreo\nstrip_tracking = false # ojo\n\n\
             # Mis reglas\n[[rules]]\npattern = \"a.com\"\nentry = \"x\"\n\n\
             [[entries]]\nid = \"opera\"\nhidden = true\n",
        )
        .unwrap();
        let mut cfg = Config::load_from(&path).unwrap();
        cfg.general.strip_tracking = true;
        cfg.rules[0].pattern = "*.b.com".into();
        cfg.rules.push(cfg.rules[0].clone());
        cfg.entries.clear();
        save_to(&path, &cfg).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        for needle in ["# cabecera", "# sobre rastreo", "# ojo", "# Mis reglas", "strip_tracking = true"] {
            assert!(text.contains(needle), "falta «{needle}» en:\n{text}");
        }
        assert!(!text.contains("entries"), "{text}");
        assert_eq!(Config::load_from(&path).unwrap(), cfg);

        // New file from scratch.
        let path2 = dir.path().join("nuevo/config.toml");
        save_to(&path2, &cfg).unwrap();
        assert_eq!(Config::load_from(&path2).unwrap(), cfg);
    }

    #[test]
    fn append_rule_keeps_comments() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(
            &path,
            "# mi config\n[general]\nstrip_tracking = true # ojo\n\n[[rules]]\npattern = \"a.com\"\nentry = \"x\"\n",
        )
        .unwrap();
        let rule = RuleConfig {
            name: None,
            kind: RuleKind::Domain,
            pattern: "app.valenciaj.example".into(),
            entry: "google-chrome/Profile 1".into(),
            private: true,
            open_in: OpenIn::Default,
            enabled: true,
        };
        append_rule_to(&path, &rule).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# mi config"));
        assert!(text.contains("# ojo"));
        let cfg = Config::load_from(&path).unwrap();
        assert_eq!(cfg.rules.len(), 2);
        assert_eq!(cfg.rules[1], rule);

        // Also works when the file does not exist yet.
        let path2 = dir.path().join("sub/new.toml");
        append_rule_to(&path2, &rule).unwrap();
        assert_eq!(Config::load_from(&path2).unwrap().rules, vec![rule]);
    }
}
