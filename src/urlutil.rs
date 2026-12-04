//! URL helpers: turning command-line arguments into URLs and removing
//! tracking parameters.

use std::path::Path;

use anyhow::{Result, bail};
use url::Url;

/// Query parameters considered tracking noise. Entries ending in `*` are
/// prefixes.
const TRACKING_PARAMS: &[&str] = &[
    "utm_*",
    "fbclid",
    "gclid",
    "gclsrc",
    "dclid",
    "gbraid",
    "wbraid",
    "msclkid",
    "yclid",
    "twclid",
    "ttclid",
    "igshid",
    "mc_cid",
    "mc_eid",
    "_hsenc",
    "_hsmi",
    "mkt_tok",
    "oly_anon_id",
    "oly_enc_id",
    "vero_id",
    "wickedid",
    "_ga",
    "_gl",
];

/// Normalises a command-line argument into something a browser can open.
///
/// * Anything with a scheme (`https://…`, `file:…`, `about:…`) is kept as is.
/// * An existing local path becomes a `file://` URL.
/// * Something that looks like a host name (`example.com/foo`,
///   `localhost:8080`) gets `https://` (or `http://` for localhost) prepended.
pub fn normalize_arg(arg: &str) -> Result<String> {
    let arg = arg.trim();
    if arg.is_empty() {
        bail!(tr!("empty URL").to_string());
    }
    if has_scheme(arg) {
        return Ok(match Url::parse(arg) {
            Ok(u) => u.to_string(),
            // Leave unparsable-but-schemed input untouched; the browser may
            // understand it (e.g. `view-source:` variants).
            Err(_) => arg.to_string(),
        });
    }
    let path = Path::new(arg);
    if path.exists() {
        let abs = std::fs::canonicalize(path)?;
        return Url::from_file_path(&abs)
            .map(|u| u.to_string())
            .map_err(|_| anyhow::anyhow!(tr!("invalid path: {path}", path = abs.display())));
    }
    if looks_like_host(arg) {
        let lower = arg.to_ascii_lowercase();
        let scheme =
            if lower.starts_with("localhost") || lower.starts_with("127.") { "http" } else { "https" };
        if let Ok(u) = Url::parse(&format!("{scheme}://{arg}")) {
            return Ok(u.to_string());
        }
    }
    bail!(tr!("\"{arg}\" does not look like a URL or an existing file", arg = arg))
}

/// File extensions that make a bare "name.ext" a file name rather than a
/// host, when guessing whether some copied text is a link.
const FILE_EXTENSIONS: &[&str] = &[
    "txt", "md", "toml", "json", "yaml", "yml", "xml", "csv", "log", "conf", "ini", "cfg", "rs", "py", "js",
    "ts", "c", "h", "cpp", "go", "java", "rb", "php", "sh", "html", "htm", "css", "pdf", "png", "jpg",
    "jpeg", "gif", "svg", "webp", "zip", "gz", "xz", "tar", "deb", "rpm", "iso", "doc", "docx", "odt", "xls",
    "xlsx", "ods", "mp3", "mp4", "mkv", "lock", "desktop",
];

/// Finds a web link in some copied text: the whole text when it is a URL
/// or a host name ("github.com/valenciaj"), otherwise the first `http(s)://`
/// or `ftp://` link inside it. Local paths and file names are ignored.
pub fn url_in_text(text: &str) -> Option<String> {
    // Only look at the beginning of huge clipboard contents.
    let text = match text.char_indices().nth(8192) {
        Some((i, _)) => &text[..i],
        None => text,
    };
    let trimmed = text.trim().trim_start_matches('<').trim_end_matches('>');
    if !trimmed.is_empty() && !trimmed.chars().any(char::is_whitespace) {
        if let Some(url) = web_url(trimmed) {
            return Some(url);
        }
        if !has_scheme(trimmed)
            && looks_like_host(trimmed)
            && !looks_like_file_name(trimmed)
            && let Ok(u) = Url::parse(&format!("https://{trimmed}"))
        {
            return Some(u.to_string());
        }
    }
    text.split(char::is_whitespace).find_map(|word| {
        let lower = word.to_ascii_lowercase();
        let start = ["https://", "http://", "ftp://"].iter().filter_map(|s| lower.find(s)).min()?;
        web_url(trim_link_end(&word[start..]))
    })
}

/// `text` as a normalised http(s)/ftp URL with a host.
fn web_url(text: &str) -> Option<String> {
    let u = Url::parse(text).ok()?;
    (matches!(u.scheme(), "http" | "https" | "ftp") && u.host_str().is_some_and(|h| !h.is_empty()))
        .then(|| u.to_string())
}

/// Drops punctuation that usually follows a link in prose: "(see
/// https://a.com/x)." → "https://a.com/x".
fn trim_link_end(link: &str) -> &str {
    let mut link = link;
    loop {
        let Some(last) = link.chars().last() else { return link };
        let unbalanced = |open: char, close: char| {
            last == close && link.matches(open).count() < link.matches(close).count()
        };
        if ".,;:!?'\"»>".contains(last) || unbalanced('(', ')') || unbalanced('[', ']') {
            link = &link[..link.len() - last.len_utf8()];
        } else {
            return link;
        }
    }
}

/// "notes.txt", "Cargo.toml": a host-like word that is really a file name.
fn looks_like_file_name(s: &str) -> bool {
    if s.contains('/') {
        return false;
    }
    let ext = s.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    FILE_EXTENSIONS.contains(&ext.as_str()) || !ext.chars().all(|c| c.is_ascii_alphabetic())
}

fn has_scheme(s: &str) -> bool {
    // RFC 3986: scheme = ALPHA *( ALPHA / DIGIT / "+" / "-" / "." ) ":"
    let Some(idx) = s.find(':') else { return false };
    let scheme = &s[..idx];
    let mut chars = scheme.chars();
    let starts_alpha = chars.next().is_some_and(|c| c.is_ascii_alphabetic());
    let rest_ok = chars.all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    if !(starts_alpha && rest_ok) {
        return false;
    }
    // "localhost:8080" / "example.com:443/x" are host:port, not schemes.
    let after = &s[idx + 1..];
    !after.chars().next().is_some_and(|c| c.is_ascii_digit())
}

fn looks_like_host(s: &str) -> bool {
    if s.chars().any(char::is_whitespace) {
        return false;
    }
    let host = s.split(['/', '?', '#']).next().unwrap_or("");
    let host = host
        .rsplit_once(':')
        .map_or(host, |(h, port)| if port.chars().all(|c| c.is_ascii_digit()) { h } else { host });
    host.eq_ignore_ascii_case("localhost") || (host.contains('.') && !host.starts_with('.'))
}

/// Returns the (lower-case, punycode) host of a URL, if any.
pub fn host_of(url: &str) -> Option<String> {
    Url::parse(url).ok()?.host_str().map(|h| h.trim_end_matches('.').to_ascii_lowercase())
}

fn is_tracking_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    TRACKING_PARAMS.iter().any(|p| match p.strip_suffix('*') {
        Some(prefix) => key.starts_with(prefix),
        None => key == *p,
    })
}

/// Whether the URL has at least one tracking parameter.
pub fn has_tracking(url: &str) -> bool {
    strip_tracking(url) != url
}

/// Removes tracking parameters from the query string, leaving every other
/// byte of the URL untouched (no re-encoding).
pub fn strip_tracking(url: &str) -> String {
    let (before_frag, frag) = match url.find('#') {
        Some(i) => (&url[..i], &url[i..]),
        None => (url, ""),
    };
    let Some(q) = before_frag.find('?') else {
        return url.to_string();
    };
    let (base, query) = (&before_frag[..q], &before_frag[q + 1..]);
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            if pair.is_empty() {
                return false;
            }
            let raw_key = pair.split('=').next().unwrap_or("");
            let key = url::form_urlencoded::parse(raw_key.as_bytes())
                .next()
                .map(|(k, _)| k.into_owned())
                .unwrap_or_default();
            !is_tracking_key(&key)
        })
        .collect();
    if kept.is_empty() { format!("{base}{frag}") } else { format!("{base}?{}{frag}", kept.join("&")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_full_urls() {
        assert_eq!(normalize_arg("https://Example.com/a").unwrap(), "https://example.com/a");
        assert_eq!(normalize_arg("about:blank").unwrap(), "about:blank");
    }

    #[test]
    fn normalizes_bare_hosts() {
        assert_eq!(normalize_arg("example.com").unwrap(), "https://example.com/");
        assert_eq!(normalize_arg("example.com/x?y=1").unwrap(), "https://example.com/x?y=1");
        assert_eq!(normalize_arg("localhost:8080").unwrap(), "http://localhost:8080/");
        assert_eq!(normalize_arg("www.ñandú.es").unwrap(), "https://www.xn--and-6ma2c.es/");
    }

    #[test]
    fn normalizes_paths() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("index.html");
        std::fs::write(&f, "hi").unwrap();
        let u = normalize_arg(f.to_str().unwrap()).unwrap();
        assert!(u.starts_with("file:///"), "{u}");
        assert!(u.ends_with("/index.html"));
    }

    #[test]
    fn rejects_garbage() {
        assert!(normalize_arg("hola mundo").is_err());
        assert!(normalize_arg("").is_err());
        assert!(normalize_arg("noesunaurl").is_err());
    }

    #[test]
    fn finds_links_in_copied_text() {
        let found = |t: &str| url_in_text(t);
        assert_eq!(found("https://Example.com/a?b=1").as_deref(), Some("https://example.com/a?b=1"));
        assert_eq!(found("  github.com/valenciaj\n").as_deref(), Some("https://github.com/valenciaj"));
        assert_eq!(found("<https://a.com/x>").as_deref(), Some("https://a.com/x"));
        assert_eq!(
            found("Look at this (see https://a.com/x_(y)), it's great.").as_deref(),
            Some("https://a.com/x_(y)")
        );
        assert_eq!(found("Link: http://a.com/p.").as_deref(), Some("http://a.com/p"));
        assert_eq!(found("«https://a.com/»").as_deref(), Some("https://a.com/"));
        assert_eq!(found("www.valenciaj.example").as_deref(), Some("https://www.valenciaj.example/"));
        // Not web links.
        assert_eq!(found("hello world"), None);
        assert_eq!(found(""), None);
        assert_eq!(found("Cargo.toml"), None);
        assert_eq!(found("v1.2"), None);
        assert_eq!(found("/home/user/file"), None);
        assert_eq!(found("file:///etc/hosts"), None);
        assert_eq!(found("mailto:someone@example.com"), None);
        assert_eq!(found("just text with a.b inside"), None);
    }

    #[test]
    fn host_extraction() {
        assert_eq!(host_of("https://App.Valenciaj.example:8443/x").as_deref(), Some("app.valenciaj.example"));
        assert_eq!(host_of("file:///tmp/x"), None);
    }

    #[test]
    fn strips_tracking() {
        assert_eq!(
            strip_tracking("https://a.com/p?utm_source=x&id=3&fbclid=abc#frag"),
            "https://a.com/p?id=3#frag"
        );
        assert_eq!(strip_tracking("https://a.com/p?utm_source=x"), "https://a.com/p");
        assert_eq!(strip_tracking("https://a.com/p?q=a%20b&UTM_MEDIUM=y"), "https://a.com/p?q=a%20b");
        assert_eq!(strip_tracking("https://a.com/p"), "https://a.com/p");
        assert!(has_tracking("https://a.com/?gclid=1"));
        assert!(!has_tracking("https://a.com/?q=1"));
    }
}
