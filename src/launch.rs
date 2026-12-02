//! Building and spawning browser command lines.

use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::browsers::{Entry, Family, Target};
use crate::config::OpenIn;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LaunchOptions {
    pub private: bool,
    pub open_in: OpenIn,
}

fn is_field_code(token: &str) -> bool {
    token.len() == 2 && token.starts_with('%') && token != "%%"
}

fn is_url_field_code(token: &str) -> bool {
    matches!(token, "%u" | "%U" | "%f" | "%F")
}

/// Builds the argv to open `url` (or just start the browser when `None`)
/// with the given entry and options.
pub fn build_command(entry: &Entry, url: Option<&str>, opts: LaunchOptions) -> Result<Vec<String>> {
    let browser = &entry.browser;
    let family = browser.family;

    // Arguments that go before the URL.
    let mut extra: Vec<String> = Vec::new();
    match &entry.target {
        Target::Default => {}
        Target::ChromiumProfile(dir) => extra.push(format!("--profile-directory={dir}")),
        Target::FirefoxProfile(name) => extra.extend(["-P".to_string(), name.clone()]),
        Target::Isolated(dir) => match family {
            Family::Chromium => extra.push(format!("--user-data-dir={}", dir.display())),
            Family::Firefox => extra.extend(["--profile".to_string(), dir.display().to_string()]),
            Family::Other => {
                bail!(tr!("\"{browser}\" does not support isolated instances", browser = browser.name))
            }
        },
    }
    extra.extend(entry.extra_args.iter().cloned());

    // Firefox takes some flags immediately before the URL
    // (`--private-window URL`); Chromium takes plain switches.
    let mut url_flags: Vec<String> = Vec::new();
    if opts.private {
        let Some(flag) = browser.private_flag() else {
            bail!(tr!("don't know how to open \"{browser}\" in private mode", browser = browser.name));
        };
        match family {
            Family::Firefox => url_flags.push(flag.to_string()),
            _ => extra.push(flag.to_string()),
        }
    }
    match (opts.open_in, family) {
        (OpenIn::Default, _) => {}
        (OpenIn::Window, Family::Chromium) => extra.push("--new-window".into()),
        (OpenIn::Tab, Family::Chromium) => {} // Chromium opens tabs by default.
        (_, Family::Firefox) if opts.private => {} // Already a new window.
        (OpenIn::Window, Family::Firefox) => url_flags.push("--new-window".into()),
        (OpenIn::Tab, Family::Firefox) => url_flags.push("--new-tab".into()),
        (_, Family::Other) => {
            eprintln!(
                "{}: {}",
                tr!("warning"),
                tr!("\"{browser}\" cannot choose between tab and window; ignored", browser = browser.name)
            )
        }
    }

    let tokens = &browser.argv;
    let clean = |t: &String| (!is_field_code(t)).then(|| t.replace("%%", "%"));
    let field = tokens.iter().position(|t| is_url_field_code(t));
    // Flatpak wraps forwarded URIs in `@@u … @@`: our switches go before
    // the opening marker and only the URL inside.
    let insert_at = match field {
        Some(f) if f > 0 && tokens[f - 1].starts_with("@@") => f - 1,
        Some(f) => f,
        None => tokens.len(),
    };

    let mut argv: Vec<String> = tokens[..insert_at].iter().filter_map(clean).collect();
    argv.extend(extra);
    argv.extend(url_flags);
    match (field, url) {
        (Some(f), Some(u)) => {
            argv.extend(tokens[insert_at..f].iter().cloned());
            argv.push(u.to_string());
            argv.extend(tokens[f + 1..].iter().filter_map(clean));
        }
        (Some(f), None) => {
            argv.extend(tokens[f + 1..].iter().filter(|t| !t.starts_with("@@")).filter_map(clean));
        }
        (None, Some(u)) => argv.push(u.to_string()),
        (None, None) => {}
    }
    if argv.is_empty() {
        bail!(tr!("empty Exec line for \"{browser}\"", browser = browser.name));
    }
    Ok(argv)
}

/// Creates the data directory of an isolated instance if needed.
pub fn prepare(entry: &Entry) -> Result<()> {
    if let Target::Isolated(dir) = &entry.target {
        std::fs::create_dir_all(dir).with_context(|| tr!("could not create {path}", path = dir.display()))?;
    }
    Ok(())
}

/// Starts the command detached from us (own session, no stdio), so it
/// survives this process and the terminal it may have been started from.
///
/// `activation_token` is an XDG activation token, needed on Wayland for the
/// browser window to receive focus.
pub fn spawn(argv: &[String], activation_token: Option<&str>) -> Result<()> {
    let (program, args) = argv.split_first().context(tr!("empty command"))?;
    let mut cmd = Command::new(program);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(token) = activation_token {
        cmd.env("XDG_ACTIVATION_TOKEN", token).env("DESKTOP_STARTUP_ID", token);
    }
    // SAFETY: setsid is async-signal-safe.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = cmd.spawn().with_context(|| tr!("could not run \"{program}\"", program = program))?;
    // Reap the child when it exits so it doesn't linger as a zombie while
    // the selector window is still open.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Shell-like rendering of an argv, for `--dry-run`.
pub fn display_argv(argv: &[String]) -> String {
    argv.iter()
        .map(|a| {
            if !a.is_empty() && a.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=@%+,".contains(c)) {
                a.clone()
            } else {
                format!("'{}'", a.replace('\'', r"'\''"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browsers::{DesktopInfo, browsers_from_desktop};
    use std::path::PathBuf;

    fn entry(exec: &str, id: &str, target: Target) -> Entry {
        let info = DesktopInfo {
            id: id.into(),
            name: id.into(),
            icon: None,
            exec: exec.into(),
            categories: "WebBrowser;".into(),
            visible: true,
        };
        let b = browsers_from_desktop(&[info]).pop().unwrap();
        Entry {
            id: id.into(),
            label: id.into(),
            subtitle: None,
            browser: b,
            target,
            extra_args: vec![],
            hidden: false,
        }
    }

    const URL: &str = "https://a.com/?q=50%25";

    fn opts(private: bool, open_in: OpenIn) -> LaunchOptions {
        LaunchOptions { private, open_in }
    }

    #[test]
    fn chromium_profile() {
        let e = entry(
            "/usr/bin/google-chrome-stable %U",
            "google-chrome",
            Target::ChromiumProfile("Profile 1".into()),
        );
        assert_eq!(
            build_command(&e, Some(URL), opts(false, OpenIn::Default)).unwrap(),
            ["/usr/bin/google-chrome-stable", "--profile-directory=Profile 1", URL]
        );
        assert_eq!(
            build_command(&e, Some(URL), opts(true, OpenIn::Window)).unwrap(),
            [
                "/usr/bin/google-chrome-stable",
                "--profile-directory=Profile 1",
                "--incognito",
                "--new-window",
                URL
            ]
        );
        assert_eq!(
            build_command(&e, None, opts(false, OpenIn::Default)).unwrap(),
            ["/usr/bin/google-chrome-stable", "--profile-directory=Profile 1"]
        );
    }

    #[test]
    fn chromium_isolated_and_edge_private() {
        let e = entry("chromium %U", "chromium", Target::Isolated(PathBuf::from("/tmp/x")));
        assert_eq!(
            build_command(&e, Some(URL), opts(false, OpenIn::Default)).unwrap(),
            ["chromium", "--user-data-dir=/tmp/x", URL]
        );
        let e = entry("/usr/bin/microsoft-edge-stable %U", "microsoft-edge", Target::Default);
        assert_eq!(
            build_command(&e, Some(URL), opts(true, OpenIn::Default)).unwrap(),
            ["/usr/bin/microsoft-edge-stable", "--inprivate", URL]
        );
    }

    #[test]
    fn firefox_variants() {
        let e = entry("firefox %u", "firefox", Target::FirefoxProfile("default-release".into()));
        assert_eq!(
            build_command(&e, Some(URL), opts(false, OpenIn::Default)).unwrap(),
            ["firefox", "-P", "default-release", URL]
        );
        assert_eq!(
            build_command(&e, Some(URL), opts(true, OpenIn::Window)).unwrap(),
            ["firefox", "-P", "default-release", "--private-window", URL]
        );
        assert_eq!(
            build_command(&e, Some(URL), opts(false, OpenIn::Tab)).unwrap(),
            ["firefox", "-P", "default-release", "--new-tab", URL]
        );
        assert_eq!(
            build_command(&e, None, opts(true, OpenIn::Default)).unwrap(),
            ["firefox", "-P", "default-release", "--private-window"]
        );
        let e = entry("firefox %u", "firefox", Target::Isolated(PathBuf::from("/tmp/ff")));
        assert_eq!(
            build_command(&e, Some(URL), opts(false, OpenIn::Window)).unwrap(),
            ["firefox", "--profile", "/tmp/ff", "--new-window", URL]
        );
    }

    #[test]
    fn flatpak_wrapping() {
        let e = entry(
            "/usr/bin/flatpak run --branch=stable --arch=x86_64 --command=brave --file-forwarding com.brave.Browser @@u %U @@",
            "com.brave.Browser",
            Target::ChromiumProfile("Default".into()),
        );
        assert_eq!(
            build_command(&e, Some(URL), opts(true, OpenIn::Default)).unwrap(),
            [
                "/usr/bin/flatpak",
                "run",
                "--branch=stable",
                "--arch=x86_64",
                "--command=brave",
                "--file-forwarding",
                "com.brave.Browser",
                "--profile-directory=Default",
                "--incognito",
                "@@u",
                URL,
                "@@"
            ]
        );
        assert_eq!(
            build_command(&e, None, opts(false, OpenIn::Default)).unwrap().last().unwrap(),
            "--profile-directory=Default"
        );
    }

    #[test]
    fn other_family_and_field_codes() {
        let e = entry("epiphany --name=x %%foo %i %U", "org.gnome.Epiphany", Target::Default);
        assert_eq!(
            build_command(&e, Some(URL), opts(false, OpenIn::Default)).unwrap(),
            ["epiphany", "--name=x", "%foo", URL]
        );
        assert!(build_command(&e, Some(URL), opts(true, OpenIn::Default)).is_err());
        // No field code at all: URL appended.
        let e = entry("/opt/browser/run", "weird-browser", Target::Default);
        assert_eq!(
            build_command(&e, Some(URL), opts(false, OpenIn::Default)).unwrap(),
            ["/opt/browser/run", URL]
        );
    }

    #[test]
    fn display() {
        assert_eq!(
            display_argv(&["a".into(), "--x=Profile 1".into(), "it's".into()]),
            r"a '--x=Profile 1' 'it'\''s'"
        );
    }
}
