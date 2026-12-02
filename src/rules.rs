//! Rule matching.
//!
//! Rules are evaluated top to bottom; the first enabled rule that matches
//! wins. See README for the pattern syntax.

use regex::{Regex, RegexBuilder};

use crate::config::{OpenIn, RuleConfig, RuleKind};
use crate::urlutil::host_of;

/// A rule ready to be evaluated (patterns pre-compiled).
#[derive(Debug, Clone)]
pub struct Rule {
    /// 1-based position in the config file, for messages.
    pub index: usize,
    pub config: RuleConfig,
    matcher: Matcher,
}

#[derive(Debug, Clone)]
enum Matcher {
    Domain(DomainPattern),
    Regex(Regex),
}

impl Rule {
    pub fn compile(index: usize, config: RuleConfig) -> Result<Self, String> {
        let matcher = match config.kind {
            RuleKind::Domain => Matcher::Domain(DomainPattern::parse(&config.pattern)?),
            RuleKind::Regex => Matcher::Regex(
                RegexBuilder::new(&config.pattern)
                    .case_insensitive(true)
                    .build()
                    .map_err(|e| format!("expresión regular no válida: {e}"))?,
            ),
        };
        Ok(Rule { index, config, matcher })
    }

    pub fn matches(&self, url: &str) -> bool {
        if !self.config.enabled {
            return false;
        }
        match &self.matcher {
            Matcher::Domain(p) => host_of(url).is_some_and(|h| p.matches(&h)),
            Matcher::Regex(r) => r.is_match(url),
        }
    }

    pub fn describe(&self) -> String {
        let kind = match self.config.kind {
            RuleKind::Domain => "domain",
            RuleKind::Regex => "regex",
        };
        let mut s = format!("#{} {} «{}» → {}", self.index, kind, self.config.pattern, self.config.entry);
        if self.config.private {
            s.push_str(" [privado]");
        }
        match self.config.open_in {
            OpenIn::Default => {}
            OpenIn::Tab => s.push_str(" [pestaña]"),
            OpenIn::Window => s.push_str(" [ventana]"),
        }
        s
    }
}

/// Compiles every rule, returning the valid ones and messages for the
/// invalid ones.
pub fn compile_all(configs: &[RuleConfig]) -> (Vec<Rule>, Vec<String>) {
    let mut ok = Vec::new();
    let mut errors = Vec::new();
    for (i, c) in configs.iter().enumerate() {
        match Rule::compile(i + 1, c.clone()) {
            Ok(r) => ok.push(r),
            Err(e) => errors.push(format!("regla #{} («{}»): {e}", i + 1, c.pattern)),
        }
    }
    (ok, errors)
}

/// Host pattern, e.g. `voiper.es`, `*.voiper.es`, `*.google.*`, `dev-*.foo.com`.
///
/// * A leading `*.` means "this domain or any subdomain of it".
/// * Any other `*` is a glob inside a single label (never crosses a dot).
/// * A lone `*` matches any host.
#[derive(Debug, Clone, PartialEq)]
pub struct DomainPattern {
    any_host: bool,
    include_subdomains: bool,
    labels: Vec<String>,
}

impl DomainPattern {
    pub fn parse(pattern: &str) -> Result<Self, String> {
        let mut p = pattern.trim().to_lowercase();
        // Be lenient with things pasted from the address bar.
        if let Some(i) = p.find("://") {
            p = p[i + 3..].to_string();
        }
        if let Some(i) = p.find(['/', '?', '#']) {
            p.truncate(i);
        }
        if let Some((h, port)) = p.rsplit_once(':')
            && port.chars().all(|c| c.is_ascii_digit())
        {
            p = h.to_string();
        }
        let p = p.trim_end_matches('.');
        if p.is_empty() {
            return Err("patrón de dominio vacío".into());
        }
        if p == "*" {
            return Ok(DomainPattern { any_host: true, include_subdomains: true, labels: vec![] });
        }
        let (include_subdomains, rest) = match p.strip_prefix("*.") {
            Some(rest) => (true, rest),
            None => (false, p),
        };
        let mut labels = Vec::new();
        for label in rest.split('.') {
            if label.is_empty() {
                return Err(format!("patrón de dominio no válido: «{pattern}»"));
            }
            if label.contains('*') {
                labels.push(label.to_string());
            } else {
                let ascii = idna::domain_to_ascii(label)
                    .map_err(|_| format!("etiqueta de dominio no válida: «{label}»"))?;
                labels.push(ascii);
            }
        }
        Ok(DomainPattern { any_host: false, include_subdomains, labels })
    }

    /// `host` must already be lower-case punycode (as returned by `host_of`).
    pub fn matches(&self, host: &str) -> bool {
        if self.any_host {
            return true;
        }
        let host_labels: Vec<&str> = host.split('.').collect();
        let n = self.labels.len();
        if host_labels.len() < n || (!self.include_subdomains && host_labels.len() != n) {
            return false;
        }
        let tail = &host_labels[host_labels.len() - n..];
        self.labels.iter().zip(tail).all(|(p, h)| glob_label(p, h))
    }
}

/// Glob match within a single label: `*` = any (possibly empty) sequence.
fn glob_label(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == text;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !text.starts_with(first) || !text[first.len()..].ends_with(last) {
        return false;
    }
    if text.len() < first.len() + last.len() {
        return false;
    }
    let mut middle = &text[first.len()..text.len() - last.len()];
    for part in &parts[1..parts.len() - 1] {
        match middle.find(part) {
            Some(i) => middle = &middle[i + part.len()..],
            None => return false,
        }
    }
    true
}

/// Returns the first rule matching `url`.
#[cfg(test)]
pub fn find_match<'a>(rules: &'a [Rule], url: &str) -> Option<&'a Rule> {
    rules.iter().find(|r| r.matches(url))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dm(p: &str, host: &str) -> bool {
        DomainPattern::parse(p).unwrap().matches(host)
    }

    #[test]
    fn exact_domain() {
        assert!(dm("voiper.es", "voiper.es"));
        assert!(!dm("voiper.es", "www.voiper.es"));
        assert!(!dm("voiper.es", "notvoiper.es"));
        assert!(dm("VOIPER.es.", "voiper.es"));
    }

    #[test]
    fn subdomains() {
        assert!(dm("*.voiper.es", "voiper.es"));
        assert!(dm("*.voiper.es", "app.voiper.es"));
        assert!(dm("*.voiper.es", "a.b.voiper.es"));
        assert!(!dm("*.voiper.es", "notvoiper.es"));
        assert!(!dm("*.voiper.es", "voiper.es.evil.com"));
    }

    #[test]
    fn label_globs() {
        assert!(dm("*.google.*", "docs.google.com"));
        assert!(dm("*.google.*", "google.es"));
        assert!(!dm("*.google.*", "google.evil.com.xx"));
        assert!(dm("mail.*.com", "mail.foo.com"));
        assert!(!dm("mail.*.com", "mail.foo.bar.com"));
        assert!(dm("dev-*.foo.com", "dev-api.foo.com"));
        assert!(!dm("dev-*.foo.com", "prod-api.foo.com"));
        assert!(dm("*", "anything.example"));
    }

    #[test]
    fn lenient_parsing() {
        assert!(dm("https://app.voiper.es/path?x", "app.voiper.es"));
        assert!(dm("voiper.es:8443", "voiper.es"));
        assert!(dm("*.ñandú.es", "www.xn--and-6ma2c.es"));
        assert!(DomainPattern::parse("a..b").is_err());
        assert!(DomainPattern::parse("").is_err());
    }

    #[test]
    fn glob_label_cases() {
        assert!(glob_label("*", ""));
        assert!(glob_label("a*b*c", "aXbYc"));
        assert!(!glob_label("a*b*c", "aXc"));
        assert!(!glob_label("ab*ba", "aba"));
    }

    fn rule(kind: RuleKind, pattern: &str, entry: &str) -> RuleConfig {
        RuleConfig {
            name: None,
            kind,
            pattern: pattern.into(),
            entry: entry.into(),
            private: false,
            open_in: OpenIn::Default,
            enabled: true,
        }
    }

    #[test]
    fn first_match_wins_and_disabled_skipped() {
        let mut disabled = rule(RuleKind::Domain, "*.voiper.es", "disabled");
        disabled.enabled = false;
        let configs = vec![
            disabled,
            rule(RuleKind::Regex, r"^https://github\.com/voiper/", "work"),
            rule(RuleKind::Domain, "*.github.com", "personal"),
            rule(RuleKind::Domain, "*.voiper.es", "work2"),
        ];
        let (rules, errs) = compile_all(&configs);
        assert!(errs.is_empty());
        let m = |u: &str| find_match(&rules, u).map(|r| r.config.entry.clone());
        assert_eq!(m("https://GitHub.com/voiper/repo").as_deref(), Some("work"));
        assert_eq!(m("https://github.com/rust-lang").as_deref(), Some("personal"));
        assert_eq!(m("https://app.voiper.es/").as_deref(), Some("work2"));
        assert_eq!(m("https://example.com/"), None);
        assert_eq!(m("file:///tmp/x.html"), None);
    }

    #[test]
    fn invalid_rules_reported() {
        let (rules, errs) =
            compile_all(&[rule(RuleKind::Regex, "(", "x"), rule(RuleKind::Domain, "ok.com", "y")]);
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].index, 2);
        assert_eq!(errs.len(), 1);
    }
}
