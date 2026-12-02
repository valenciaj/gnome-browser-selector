//! Rule matching.
//!
//! Rules are evaluated top to bottom; the first enabled rule that matches
//! wins. See README for the pattern syntax.

use regex::{Regex, RegexBuilder};
use url::Url;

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
    Prefix(PrefixPattern),
    Regex(Regex),
}

impl Rule {
    pub fn compile(index: usize, config: RuleConfig) -> Result<Self, String> {
        let matcher = match config.kind {
            RuleKind::Domain => Matcher::Domain(DomainPattern::parse(&config.pattern)?),
            RuleKind::Prefix => Matcher::Prefix(PrefixPattern::parse(&config.pattern)?),
            RuleKind::Regex => Matcher::Regex(
                RegexBuilder::new(&config.pattern)
                    .case_insensitive(true)
                    .build()
                    .map_err(|e| tr!("invalid regular expression: {error}", error = e))?,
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
            Matcher::Prefix(p) => p.matches(url),
            Matcher::Regex(r) => r.is_match(url),
        }
    }

    pub fn describe(&self) -> String {
        let kind = match self.config.kind {
            RuleKind::Domain => "domain",
            RuleKind::Prefix => "prefix",
            RuleKind::Regex => "regex",
        };
        let mut s = format!("#{} {} \"{}\" → {}", self.index, kind, self.config.pattern, self.config.entry);
        if self.config.private {
            s.push_str(&format!(" [{}]", tr!("private")));
        }
        match self.config.open_in {
            OpenIn::Default => {}
            OpenIn::Tab => s.push_str(&format!(" [{}]", tr!("tab"))),
            OpenIn::Window => s.push_str(&format!(" [{}]", tr!("window"))),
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
            Err(e) => errors.push(tr!(
                "rule #{n} (\"{pattern}\"): {error}",
                n = i + 1,
                pattern = c.pattern,
                error = e
            )),
        }
    }
    (ok, errors)
}

/// Host pattern, e.g. `valenciaj.example`, `*.valenciaj.example`, `*.google.*`, `dev-*.foo.com`.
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
            return Err(tr!("empty domain pattern").into());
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
                return Err(tr!("invalid domain pattern: \"{pattern}\"", pattern = pattern));
            }
            if label.contains('*') {
                labels.push(label.to_string());
            } else {
                let ascii = idna::domain_to_ascii(label)
                    .map_err(|_| tr!("invalid domain label: \"{label}\"", label = label))?;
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

/// URL prefix, e.g. `github.com/valenciaj` or `https://gitlab.com/grupo/`.
///
/// * Without a scheme it applies to both `http://` and `https://`.
/// * Case-insensitive; the host is normalised (punycode).
/// * Respects path segments: `github.com/valenciaj` matches `…/valenciaj`,
///   `…/valenciaj/repo` and `…/valenciaj?tab=x`, but not `…/valenciaj-labs`.
///   A trailing `*` turns that off (`github.com/valenciaj*`).
#[derive(Debug, Clone, PartialEq)]
pub struct PrefixPattern {
    scheme: Option<String>,
    /// Everything after `://`, lower-case.
    rest: String,
    partial: bool,
}

impl PrefixPattern {
    pub fn parse(pattern: &str) -> Result<Self, String> {
        let p = pattern.trim();
        let partial = p.ends_with('*');
        let p = p.trim_end_matches('*');
        if p.is_empty() {
            return Err(tr!("empty prefix").into());
        }
        if p.contains('*') {
            return Err(tr!("in a prefix, \"*\" is only allowed at the end").into());
        }
        let (scheme, body) = match p.split_once("://") {
            Some((s, b)) => (Some(s.to_ascii_lowercase()), b),
            None => (None, p),
        };
        if body.is_empty() {
            return Err(tr!("the prefix has no domain").into());
        }
        let parse_scheme = scheme.as_deref().unwrap_or("https");
        let url = Url::parse(&format!("{parse_scheme}://{body}"))
            .map_err(|e| tr!("invalid prefix: {error}", error = e))?;
        if url.host_str().is_none_or(str::is_empty) {
            return Err(tr!("the prefix has no domain").into());
        }
        let normalized = url.as_str();
        let mut rest = normalized[normalized.find("://").map_or(0, |i| i + 3)..].to_lowercase();
        // The URL parser adds "/" after a bare host; with a trailing "*"
        // ("github.co*") the user wants the raw text instead.
        if partial && !body.contains(['/', '?', '#']) {
            rest = rest.trim_end_matches('/').to_string();
        }
        Ok(PrefixPattern { scheme, rest, partial })
    }

    /// `url` must be normalised (as `urlutil::normalize_arg` returns it).
    pub fn matches(&self, url: &str) -> bool {
        let lower = url.to_lowercase();
        let Some((scheme, rest)) = lower.split_once("://") else { return false };
        let scheme_ok = match &self.scheme {
            Some(s) => s == scheme,
            None => scheme == "http" || scheme == "https",
        };
        if !scheme_ok || !rest.starts_with(&self.rest) {
            return false;
        }
        if self.partial || self.rest.ends_with(['/', '?', '#', '&', '=']) {
            return true;
        }
        matches!(rest[self.rest.len()..].chars().next(), None | Some('/' | '?' | '#'))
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

/// Rules the selector can offer to remember for `url`: the exact host,
/// then (for http/https) prefixes with the first one and two path
/// segments, e.g. `github.com`, `github.com/valenciaj`,
/// `github.com/valenciaj/dotfiles`.
pub fn remember_options(url: &str) -> Vec<(RuleKind, String)> {
    let Ok(u) = Url::parse(url) else { return vec![] };
    let Some(host) = u.host_str().map(|h| h.trim_end_matches('.').to_ascii_lowercase()) else {
        return vec![];
    };
    if host.is_empty() {
        return vec![];
    }
    let mut out = vec![(RuleKind::Domain, host.clone())];
    if !matches!(u.scheme(), "http" | "https") {
        return out;
    }
    let authority = match u.port() {
        Some(port) => format!("{host}:{port}"),
        None => host,
    };
    let segments: Vec<&str> =
        u.path_segments().map(|s| s.take_while(|seg| !seg.is_empty()).take(2).collect()).unwrap_or_default();
    for k in 1..=segments.len() {
        out.push((RuleKind::Prefix, format!("{authority}/{}", segments[..k].join("/"))));
    }
    out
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
        assert!(dm("valenciaj.example", "valenciaj.example"));
        assert!(!dm("valenciaj.example", "www.valenciaj.example"));
        assert!(!dm("valenciaj.example", "notvalenciaj.example"));
        assert!(dm("VALENCIAJ.example.", "valenciaj.example"));
    }

    #[test]
    fn subdomains() {
        assert!(dm("*.valenciaj.example", "valenciaj.example"));
        assert!(dm("*.valenciaj.example", "app.valenciaj.example"));
        assert!(dm("*.valenciaj.example", "a.b.valenciaj.example"));
        assert!(!dm("*.valenciaj.example", "notvalenciaj.example"));
        assert!(!dm("*.valenciaj.example", "valenciaj.example.evil.com"));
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
        assert!(dm("https://app.valenciaj.example/path?x", "app.valenciaj.example"));
        assert!(dm("valenciaj.example:8443", "valenciaj.example"));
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

    fn pm(p: &str, url: &str) -> bool {
        PrefixPattern::parse(p).unwrap().matches(url)
    }

    #[test]
    fn prefix_respects_segments() {
        let p = "github.com/valenciaj";
        assert!(pm(p, "https://github.com/valenciaj"));
        assert!(pm(p, "https://github.com/valenciaj/repo/pulls"));
        assert!(pm(p, "http://github.com/valenciaj?tab=repositories"));
        assert!(pm(p, "https://github.com/valenciaj#readme"));
        assert!(pm(p, "https://github.com/Valenciaj/Repo"));
        assert!(!pm(p, "https://github.com/valenciaj-labs"));
        assert!(!pm(p, "https://github.com/other/valenciaj"));
        assert!(!pm(p, "https://gist.github.com/valenciaj"));
        assert!(!pm(p, "ftp://github.com/valenciaj"));
        assert!(!pm(p, "about:blank"));
    }

    #[test]
    fn prefix_variants() {
        // Explicit scheme.
        assert!(pm("https://github.com/valenciaj/", "https://github.com/valenciaj/x"));
        assert!(!pm("https://github.com/valenciaj/", "http://github.com/valenciaj/x"));
        // Trailing "*": raw prefix.
        assert!(pm("github.com/valen*", "https://github.com/valenciaj-labs/x"));
        assert!(pm("github.co*", "https://github.community/"));
        // Bare host: the whole site, but not look-alike hosts.
        assert!(pm("github.com", "https://github.com/anything"));
        assert!(!pm("github.com", "https://github.com.evil.com/"));
        // Case, IDN and ports.
        assert!(pm("GitHub.com/VALENCIAJ", "https://github.com/valenciaj/x"));
        assert!(pm("ñandú.es/tienda", "https://xn--and-6ma2c.es/tienda/1"));
        assert!(pm("localhost:8080/app", "http://localhost:8080/app/x"));
        assert!(!pm("localhost:8080/app", "http://localhost:9090/app/x"));
        // Query prefixes.
        assert!(pm("github.com/search?q=", "https://github.com/search?q=rust"));
    }

    #[test]
    fn prefix_errors() {
        assert!(PrefixPattern::parse("").is_err());
        assert!(PrefixPattern::parse("*").is_err());
        assert!(PrefixPattern::parse("github.com/a*b").is_err());
        assert!(PrefixPattern::parse("https://").is_err());
    }

    #[test]
    fn remember_options_for_urls() {
        let opts = |u: &str| -> Vec<String> {
            remember_options(u).into_iter().map(|(k, p)| format!("{k:?}:{p}")).collect()
        };
        assert_eq!(
            opts("https://github.com/valenciaj/dotfiles/pulls?q=1"),
            ["Domain:github.com", "Prefix:github.com/valenciaj", "Prefix:github.com/valenciaj/dotfiles"]
        );
        assert_eq!(opts("https://app.valenciaj.example/"), ["Domain:app.valenciaj.example"]);
        assert_eq!(opts("https://app.valenciaj.example"), ["Domain:app.valenciaj.example"]);
        assert_eq!(opts("http://localhost:8080/app"), ["Domain:localhost", "Prefix:localhost:8080/app"]);
        assert_eq!(opts("https://a.com//x"), ["Domain:a.com"]);
        assert!(opts("file:///tmp/x.html").is_empty());
        assert!(opts("about:blank").is_empty());

        // Every option, turned into a rule, must match the URL it came from.
        for url in [
            "https://github.com/Valenciaj/Dotfiles/pulls",
            "http://localhost:8080/app/x",
            "https://xn--and-6ma2c.es/tienda/caf%C3%A9",
            "https://a.com/b%20c/d?x=1#y",
        ] {
            for (kind, pattern) in remember_options(url) {
                let r = Rule::compile(1, rule(kind, &pattern, "e")).unwrap();
                assert!(r.matches(url), "{pattern} no coincide con {url}");
            }
        }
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
        let mut disabled = rule(RuleKind::Domain, "*.valenciaj.example", "disabled");
        disabled.enabled = false;
        let configs = vec![
            disabled,
            rule(RuleKind::Regex, r"^https://github\.com/valenciaj-labs/", "work"),
            rule(RuleKind::Prefix, "github.com/valenciaj", "personal-gh"),
            rule(RuleKind::Domain, "*.github.com", "personal"),
            rule(RuleKind::Domain, "*.valenciaj.example", "work2"),
        ];
        let (rules, errs) = compile_all(&configs);
        assert!(errs.is_empty());
        let m = |u: &str| find_match(&rules, u).map(|r| r.config.entry.clone());
        assert_eq!(m("https://GitHub.com/valenciaj-labs/repo").as_deref(), Some("work"));
        assert_eq!(m("https://github.com/rust-lang").as_deref(), Some("personal"));
        assert_eq!(m("https://github.com/valenciaj/gnome-browser-selector").as_deref(), Some("personal-gh"));
        assert_eq!(m("https://app.valenciaj.example/").as_deref(), Some("work2"));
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
