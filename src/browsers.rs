//! Browser and profile discovery.
//!
//! Browsers are the applications registered for `x-scheme-handler/https`.
//! For known browser families (Chromium-based and Firefox-based) the
//! profiles are read from the browser's own data (`Local State`,
//! `profiles.ini`), producing one entry per profile.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk::gio;
use gtk::gio::prelude::*;

use crate::config::{APP_ID, Config, expand_tilde};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Chromium,
    Firefox,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Packaging {
    Native,
    Flatpak(String),
    Snap(String),
}

/// Static knowledge about a browser.
#[derive(Debug)]
pub struct Known {
    /// Executable names, flatpak ids or desktop ids that identify it.
    pub names: &'static [&'static str],
    pub family: Family,
    /// Chromium: data dir relative to `$XDG_CONFIG_HOME`.
    /// Firefox: profiles dir relative to `$HOME`.
    pub data: &'static str,
    pub private_flag: &'static str,
}

const KNOWN: &[Known] = &[
    Known {
        names: &["google-chrome", "google-chrome-stable", "com.google.Chrome"],
        family: Family::Chromium,
        data: "google-chrome",
        private_flag: "--incognito",
    },
    Known {
        names: &["google-chrome-beta", "com.google.Chrome.beta", "com.google.ChromeBeta"],
        family: Family::Chromium,
        data: "google-chrome-beta",
        private_flag: "--incognito",
    },
    Known {
        names: &["google-chrome-unstable", "com.google.ChromeDev"],
        family: Family::Chromium,
        data: "google-chrome-unstable",
        private_flag: "--incognito",
    },
    Known {
        names: &[
            "chromium",
            "chromium-browser",
            "org.chromium.Chromium",
            "io.github.ungoogled_software.ungoogled_chromium",
        ],
        family: Family::Chromium,
        data: "chromium",
        private_flag: "--incognito",
    },
    Known {
        names: &["brave-browser", "brave-browser-stable", "brave", "com.brave.Browser"],
        family: Family::Chromium,
        data: "BraveSoftware/Brave-Browser",
        private_flag: "--incognito",
    },
    Known {
        names: &["brave-browser-beta"],
        family: Family::Chromium,
        data: "BraveSoftware/Brave-Browser-Beta",
        private_flag: "--incognito",
    },
    Known {
        names: &["brave-browser-nightly"],
        family: Family::Chromium,
        data: "BraveSoftware/Brave-Browser-Nightly",
        private_flag: "--incognito",
    },
    Known {
        names: &["microsoft-edge", "microsoft-edge-stable", "com.microsoft.Edge"],
        family: Family::Chromium,
        data: "microsoft-edge",
        private_flag: "--inprivate",
    },
    Known {
        names: &["microsoft-edge-beta"],
        family: Family::Chromium,
        data: "microsoft-edge-beta",
        private_flag: "--inprivate",
    },
    Known {
        names: &["microsoft-edge-dev"],
        family: Family::Chromium,
        data: "microsoft-edge-dev",
        private_flag: "--inprivate",
    },
    Known {
        names: &["vivaldi", "vivaldi-stable", "com.vivaldi.Vivaldi"],
        family: Family::Chromium,
        data: "vivaldi",
        private_flag: "--incognito",
    },
    Known {
        names: &["opera", "com.opera.Opera"],
        family: Family::Chromium,
        data: "opera",
        private_flag: "--incognito",
    },
    Known {
        names: &["opera-beta"],
        family: Family::Chromium,
        data: "opera-beta",
        private_flag: "--incognito",
    },
    Known {
        names: &[
            "firefox",
            "firefox-esr",
            "firefox-beta",
            "firefox-devedition",
            "firefox-nightly",
            "org.mozilla.firefox",
            "org.mozilla.firefox.desktop",
        ],
        family: Family::Firefox,
        data: ".mozilla/firefox",
        private_flag: "--private-window",
    },
    Known {
        names: &["librewolf", "io.gitlab.librewolf-community"],
        family: Family::Firefox,
        data: ".librewolf",
        private_flag: "--private-window",
    },
    Known {
        names: &["waterfox", "net.waterfox.waterfox"],
        family: Family::Firefox,
        data: ".waterfox",
        private_flag: "--private-window",
    },
    Known {
        names: &["floorp", "one.ablaze.floorp"],
        family: Family::Firefox,
        data: ".floorp",
        private_flag: "--private-window",
    },
    Known {
        names: &["zen", "zen-browser", "app.zen_browser.zen"],
        family: Family::Firefox,
        data: ".zen",
        private_flag: "--private-window",
    },
];

/// Raw information from a `.desktop` file.
#[derive(Debug, Clone)]
pub struct DesktopInfo {
    /// Desktop id without the `.desktop` suffix.
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub exec: String,
    pub categories: String,
    pub visible: bool,
}

#[derive(Debug)]
pub struct Browser {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    /// Exec line split into arguments (field codes still present).
    pub argv: Vec<String>,
    pub family: Family,
    pub packaging: Packaging,
    pub known: Option<&'static Known>,
}

impl Browser {
    pub fn private_flag(&self) -> Option<&'static str> {
        self.known.map(|k| k.private_flag)
    }

    /// Candidate data directories, most likely first.
    fn data_dirs(&self, home: &Path, config_home: &Path) -> Vec<PathBuf> {
        let Some(known) = self.known else { return vec![] };
        let data = Path::new(known.data);
        let xdg_rel = PathBuf::from(known.data.trim_start_matches('.'));
        match (&self.packaging, known.family) {
            (Packaging::Native, Family::Chromium) => vec![config_home.join(data)],
            (Packaging::Native, _) => vec![home.join(data), config_home.join(xdg_rel)],
            (Packaging::Flatpak(app), Family::Chromium) => {
                vec![home.join(".var/app").join(app).join("config").join(data)]
            }
            (Packaging::Flatpak(app), _) => {
                let base = home.join(".var/app").join(app);
                vec![base.join(data), base.join("config").join(xdg_rel)]
            }
            (Packaging::Snap(snap), Family::Chromium) => {
                let base = home.join("snap").join(snap);
                let last = data.file_name().map(PathBuf::from).unwrap_or_default();
                vec![base.join("common").join(last), base.join("current/.config").join(data)]
            }
            (Packaging::Snap(snap), _) => {
                let base = home.join("snap").join(snap);
                vec![base.join("common").join(data), base.join("current").join(data)]
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// Launch the browser without choosing a profile.
    Default,
    /// Chromium `--profile-directory=<dir>`.
    ChromiumProfile(String),
    /// Firefox `-P <name>`.
    FirefoxProfile(String),
    /// Isolated data directory (`--user-data-dir` / `--profile`).
    Isolated(PathBuf),
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub label: String,
    /// Secondary text (usually the browser name for profile entries).
    pub subtitle: Option<String>,
    pub browser: Rc<Browser>,
    pub target: Target,
    pub extra_args: Vec<String>,
    pub hidden: bool,
}

#[derive(Debug, Default)]
pub struct Catalog {
    pub browsers: Vec<Rc<Browser>>,
    /// All entries, in display order (hidden ones included).
    pub entries: Vec<Entry>,
}

impl Catalog {
    pub fn visible(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| !e.hidden)
    }

    /// Finds an entry by id. A bare browser id is accepted too and opens
    /// that browser without selecting a profile.
    pub fn find(&self, id: &str) -> Option<Entry> {
        if let Some(e) = self.entries.iter().find(|e| e.id == id) {
            return Some(e.clone());
        }
        let b = self.browsers.iter().find(|b| b.id == id)?;
        Some(Entry {
            id: b.id.clone(),
            label: b.name.clone(),
            subtitle: None,
            browser: b.clone(),
            target: Target::Default,
            extra_args: vec![],
            hidden: false,
        })
    }

    /// Discovers installed browsers through GIO and applies the config.
    /// Discovers browsers, listing the user's usual browser first.
    pub fn load(config: &Config) -> (Catalog, Vec<String>) {
        Self::discover(config, crate::default_browser::usual_browser().as_deref())
    }

    /// `preferred` is a desktop id (e.g. the previous default browser) to
    /// list first.
    pub fn discover(config: &Config, preferred: Option<&str>) -> (Catalog, Vec<String>) {
        // Registered URL handlers, plus browser launchers that accept URLs
        // but declare no MIME types (e.g. a hand-made "Brave (Tor)").
        let infos = gio::AppInfo::all_for_type("x-scheme-handler/https")
            .into_iter()
            .chain(gio::AppInfo::all_for_type("x-scheme-handler/http"))
            .filter_map(|a| a.downcast::<gio_unix::DesktopAppInfo>().ok())
            .chain(
                gio::AppInfo::all()
                    .into_iter()
                    .filter_map(|a| a.downcast::<gio_unix::DesktopAppInfo>().ok())
                    .filter(|d| {
                        let is_browser =
                            d.categories().is_some_and(|c| c.split(';').any(|c| c == "WebBrowser"));
                        let exec =
                            d.commandline().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                        is_browser && accepts_urls(&exec)
                    }),
            )
            .map(|d| DesktopInfo {
                id: d.id().map(|s| s.trim_end_matches(".desktop").to_string()).unwrap_or_default(),
                name: d.name().to_string(),
                icon: d.icon().and_then(|i| IconExt::to_string(&i)).map(|s| s.to_string()),
                exec: d.commandline().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
                categories: d.categories().map(|s| s.to_string()).unwrap_or_default(),
                visible: d.should_show(),
            })
            .collect::<Vec<_>>();
        let home = gtk::glib::home_dir();
        let config_home = gtk::glib::user_config_dir();
        Self::build(&infos, config, preferred, &home, &config_home)
    }

    /// Pure part of the discovery, testable without GIO.
    pub fn build(
        infos: &[DesktopInfo],
        config: &Config,
        preferred: Option<&str>,
        home: &Path,
        config_home: &Path,
    ) -> (Catalog, Vec<String>) {
        let mut warnings = Vec::new();
        let mut browsers = browsers_from_desktop(infos);
        // The user's usual browser first, the rest alphabetically.
        browsers.sort_by_key(|b| {
            let preferred = config_preferred(preferred, b);
            (!preferred, b.name.to_lowercase())
        });

        let mut entries = Vec::new();
        for b in &browsers {
            entries.extend(entries_for_browser(b, home, config_home));
        }

        for inst in &config.instances {
            let Some(b) = browsers.iter().find(|b| b.id == inst.browser) else {
                warnings.push(tr!(
                    "instance \"{id}\": browser \"{browser}\" not found",
                    id = inst.id,
                    browser = inst.browser
                ));
                continue;
            };
            let target = match (&inst.data_dir, &inst.profile, b.family) {
                (Some(dir), _, Family::Chromium | Family::Firefox) => Target::Isolated(expand_tilde(dir)),
                (None, Some(p), Family::Chromium) => Target::ChromiumProfile(p.clone()),
                (None, Some(p), Family::Firefox) => Target::FirefoxProfile(p.clone()),
                (Some(_), _, Family::Other) | (None, Some(_), Family::Other) => {
                    warnings.push(tr!(
                        "instance \"{id}\": \"{browser}\" supports neither profiles nor isolated data; use \"args\"",
                        id = inst.id,
                        browser = b.name
                    ));
                    Target::Default
                }
                (None, None, _) => Target::Default,
            };
            entries.push(Entry {
                id: inst.id.clone(),
                label: inst.label.clone(),
                subtitle: Some(b.name.clone()),
                browser: b.clone(),
                target,
                extra_args: inst.args.clone(),
                hidden: false,
            });
        }

        // Overrides: label/hidden, and ordering (listed ones first).
        let mut ordered = Vec::with_capacity(entries.len());
        for ov in &config.entries {
            match entries.iter().position(|e| e.id == ov.id) {
                Some(pos) => {
                    let mut e = entries.remove(pos);
                    if let Some(l) = &ov.label {
                        e.label = l.clone();
                    }
                    e.hidden = ov.hidden;
                    ordered.push(e);
                }
                None => warnings.push(tr!("entry \"{id}\" not found (see --list)", id = ov.id)),
            }
        }
        ordered.extend(entries);

        (Catalog { browsers, entries: ordered }, warnings)
    }
}

fn config_preferred(preferred: Option<&str>, b: &Browser) -> bool {
    preferred.is_some_and(|p| p.trim_end_matches(".desktop") == b.id)
}

/// Whether an Exec line takes URLs or files (`%u`, `%U`, `%f`, `%F`).
/// Web-app shortcuts (`chrome --app-id=…`) don't, and are left out.
pub fn accepts_urls(exec: &str) -> bool {
    split_exec(exec).iter().any(|t| matches!(t.as_str(), "%u" | "%U" | "%f" | "%F"))
}

/// Splits an Exec line, as GLib does for desktop files.
pub fn split_exec(exec: &str) -> Vec<String> {
    gtk::glib::shell_parse_argv(exec)
        .map(|v| v.into_iter().map(|s| s.to_string_lossy().into_owned()).collect())
        .unwrap_or_else(|_| exec.split_whitespace().map(str::to_string).collect())
}

fn basename(s: &str) -> &str {
    s.rsplit('/').next().unwrap_or(s)
}

/// Program and packaging of an Exec argv (skips `env VAR=…` prefixes).
fn analyze_argv(argv: &[String]) -> (String, Packaging, Vec<String>) {
    let mut i = 0;
    if argv.first().is_some_and(|a| basename(a) == "env") {
        i = 1;
        while argv.get(i).is_some_and(|a| a.contains('=') && !a.starts_with('-')) {
            i += 1;
        }
    }
    let program = argv.get(i).cloned().unwrap_or_default();
    let mut names = vec![basename(&program).to_string()];

    if basename(&program) == "flatpak" && argv[i..].iter().any(|a| a == "run") {
        let after_run = argv[i..].iter().skip_while(|a| *a != "run").skip(1);
        let mut app_id = None;
        for a in after_run {
            if let Some(cmd) = a.strip_prefix("--command=") {
                names.push(basename(cmd).to_string());
            } else if !a.starts_with('-') && !a.starts_with("@@") && !a.starts_with('%') {
                app_id = Some(a.clone());
                break;
            }
        }
        if let Some(id) = app_id {
            names.push(id.clone());
            return (program, Packaging::Flatpak(id), names);
        }
    }
    if let Some(rest) = program.strip_prefix("/snap/bin/") {
        let snap = rest.split('.').next().unwrap_or(rest).to_string();
        names.push(snap.clone());
        return (program, Packaging::Snap(snap), names);
    }
    (program, Packaging::Native, names)
}

fn find_known(names: &[String]) -> Option<&'static Known> {
    KNOWN.iter().find(|k| names.iter().any(|n| k.names.contains(&n.as_str())))
}

fn is_self(info: &DesktopInfo, program: &str) -> bool {
    info.id.starts_with(APP_ID) || basename(program) == env!("CARGO_PKG_NAME")
}

/// Turns desktop entries into browsers: filters non-browsers, ourselves,
/// and duplicates (several desktop files launching the same program, e.g.
/// `google-chrome.desktop` and the hidden `com.google.Chrome.desktop`).
pub fn browsers_from_desktop(infos: &[DesktopInfo]) -> Vec<Rc<Browser>> {
    // Visible desktop files win over hidden aliases.
    let mut sorted: Vec<&DesktopInfo> = infos.iter().collect();
    sorted.sort_by_key(|i| !i.visible);

    let mut seen_ids = std::collections::HashSet::new();
    let mut by_key: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<Rc<Browser>> = Vec::new();
    let mut order: Vec<(usize, Rc<Browser>)> = Vec::new();

    for info in sorted {
        if !seen_ids.insert(info.id.clone()) {
            continue;
        }
        let argv = split_exec(&info.exec);
        let (program, packaging, mut names) = analyze_argv(&argv);
        if program.is_empty() || is_self(info, &program) {
            continue;
        }
        names.push(info.id.clone());
        let known = find_known(&names);
        let is_browser = known.is_some() || info.categories.split(';').any(|c| c == "WebBrowser");
        if !is_browser {
            continue;
        }
        let key = dedup_key(&program, &packaging, &argv);
        if by_key.contains_key(&key) {
            continue;
        }
        let browser = Rc::new(Browser {
            id: info.id.clone(),
            name: info.name.clone(),
            icon: info.icon.clone(),
            argv,
            family: known.map_or(Family::Other, |k| k.family),
            packaging,
            known,
        });
        let original_pos = infos.iter().position(|i| i.id == info.id).unwrap_or(usize::MAX);
        by_key.insert(key, original_pos);
        order.push((original_pos, browser));
    }
    order.sort_by_key(|(pos, _)| *pos);
    out.extend(order.into_iter().map(|(_, b)| b));
    out
}

fn dedup_key(program: &str, packaging: &Packaging, argv: &[String]) -> String {
    match packaging {
        Packaging::Flatpak(id) => format!("flatpak:{id}"),
        Packaging::Snap(s) => format!("snap:{s}"),
        Packaging::Native => {
            let resolved = if program.contains('/') {
                PathBuf::from(program)
            } else {
                gtk::glib::find_program_in_path(program).unwrap_or_else(|| PathBuf::from(program))
            };
            let resolved = std::fs::canonicalize(&resolved).unwrap_or(resolved);
            // Arguments matter (e.g. `chromium --user-data-dir=X` wrappers).
            let args: Vec<&str> =
                argv.iter().skip(1).map(String::as_str).filter(|a| !a.starts_with('%')).collect();
            format!("{}|{}", resolved.display(), args.join(" "))
        }
    }
}

fn entries_for_browser(b: &Rc<Browser>, home: &Path, config_home: &Path) -> Vec<Entry> {
    let dirs = b.data_dirs(home, config_home);
    let profiles: Vec<(String, String, Target)> = match b.family {
        Family::Chromium => dirs
            .iter()
            .find_map(|d| chromium_profiles(&d.join("Local State")))
            .unwrap_or_default()
            .into_iter()
            .map(|p| (p.dir.clone(), p.label, Target::ChromiumProfile(p.dir)))
            .collect(),
        Family::Firefox => dirs
            .iter()
            .find_map(|d| firefox_profiles(&d.join("profiles.ini")))
            .unwrap_or_default()
            .into_iter()
            .map(|name| (name.clone(), name.clone(), Target::FirefoxProfile(name)))
            .collect(),
        Family::Other => vec![],
    };

    if profiles.len() <= 1 {
        // A single profile behaves exactly like the browser itself.
        return vec![Entry {
            id: b.id.clone(),
            label: b.name.clone(),
            subtitle: None,
            browser: b.clone(),
            target: Target::Default,
            extra_args: vec![],
            hidden: false,
        }];
    }
    profiles
        .into_iter()
        .map(|(key, label, target)| Entry {
            id: format!("{}/{}", b.id, key),
            label,
            subtitle: Some(b.name.clone()),
            browser: b.clone(),
            target,
            extra_args: vec![],
            hidden: false,
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChromiumProfile {
    pub dir: String,
    pub label: String,
}

/// Reads the profiles listed in a Chromium `Local State` file.
pub fn chromium_profiles(local_state: &Path) -> Option<Vec<ChromiumProfile>> {
    let text = std::fs::read_to_string(local_state).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let profile = json.get("profile")?;
    let cache = profile.get("info_cache")?.as_object()?;

    let mut dirs: Vec<String> = profile
        .get("profiles_order")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    dirs.retain(|d| cache.contains_key(d));
    let mut rest: Vec<String> = cache.keys().filter(|k| !dirs.contains(k)).cloned().collect();
    rest.sort_by_key(|d| profile_sort_key(d));
    dirs.extend(rest);

    let name_of = |d: &str| -> String {
        let n = cache[d].get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
        if n.is_empty() { d.to_string() } else { n.to_string() }
    };
    let names: Vec<String> = dirs.iter().map(|d| name_of(d)).collect();
    let profiles = dirs
        .iter()
        .zip(&names)
        .map(|(d, n)| {
            let duplicated = names.iter().filter(|x| *x == n).count() > 1;
            let label = if duplicated {
                let user = cache[d].get("user_name").and_then(|v| v.as_str()).unwrap_or("").trim();
                if user.is_empty() { format!("{n} ({d})") } else { format!("{n} ({user})") }
            } else {
                n.clone()
            };
            ChromiumProfile { dir: d.clone(), label }
        })
        .collect();
    Some(profiles)
}

/// "Default" first, then "Profile N" by number.
fn profile_sort_key(dir: &str) -> (u8, u64, String) {
    if dir == "Default" {
        return (0, 0, String::new());
    }
    match dir.strip_prefix("Profile ").and_then(|n| n.parse().ok()) {
        Some(n) => (1, n, String::new()),
        None => (2, 0, dir.to_string()),
    }
}

/// Reads profile names from a Firefox `profiles.ini`.
pub fn firefox_profiles(ini: &Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(ini).ok()?;
    let mut names = Vec::new();
    let mut in_profile = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_profile = line.starts_with("[Profile");
        } else if in_profile && let Some(name) = line.strip_prefix("Name=") {
            names.push(name.trim().to_string());
        }
    }
    Some(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{EntryOverride, InstanceConfig};

    fn info(id: &str, name: &str, exec: &str, visible: bool) -> DesktopInfo {
        DesktopInfo {
            id: id.into(),
            name: name.into(),
            icon: Some(id.into()),
            exec: exec.into(),
            categories: "Network;WebBrowser;".into(),
            visible,
        }
    }

    #[test]
    fn analyzes_flatpak_and_snap() {
        let argv = split_exec(
            "/usr/bin/flatpak run --branch=stable --arch=x86_64 --command=brave --file-forwarding com.brave.Browser @@u %U @@",
        );
        let (_, pkg, names) = analyze_argv(&argv);
        assert_eq!(pkg, Packaging::Flatpak("com.brave.Browser".into()));
        assert!(names.contains(&"brave".to_string()));

        let argv = split_exec(
            "env BAMF_DESKTOP_FILE_HINT=/var/lib/snapd/desktop/applications/firefox_firefox.desktop /snap/bin/firefox %u",
        );
        let (prog, pkg, _) = analyze_argv(&argv);
        assert_eq!(prog, "/snap/bin/firefox");
        assert_eq!(pkg, Packaging::Snap("firefox".into()));
    }

    #[test]
    fn dedups_hidden_aliases_and_skips_non_browsers() {
        let mut not_browser = info("org.example.Notes", "Notes", "notes %u", true);
        not_browser.categories = "Office;".into();
        let infos = vec![
            info("com.google.Chrome", "Google Chrome", "/usr/bin/google-chrome-stable %U", false),
            info("google-chrome", "Google Chrome", "/usr/bin/google-chrome-stable %U", true),
            info("firefox", "Firefox", "firefox %u", true),
            info("es.valenciaj.BrowserSelector", "Selector", "gnome-browser-selector %U", true),
            not_browser,
        ];
        let browsers = browsers_from_desktop(&infos);
        let ids: Vec<_> = browsers.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, ["google-chrome", "firefox"]);
        assert_eq!(browsers[0].family, Family::Chromium);
        assert_eq!(browsers[1].family, Family::Firefox);
    }

    #[test]
    fn wrapper_with_extra_args_is_a_separate_browser() {
        let infos = vec![
            info("brave-browser", "Brave Web Browser", "/usr/bin/brave-browser-stable %U", true),
            info("com.brave.Browser", "Brave Web Browser", "/usr/bin/brave-browser-stable %U", false),
            info("brave-tor", "Brave (Tor)", "/usr/bin/brave-browser-stable --tor %U", true),
        ];
        let browsers = browsers_from_desktop(&infos);
        let ids: Vec<_> = browsers.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, ["brave-browser", "brave-tor"]);
        assert_eq!(browsers[1].family, Family::Chromium);
        assert!(accepts_urls("/usr/bin/brave-browser-stable --tor %U"));
        assert!(!accepts_urls("/opt/google/chrome/google-chrome --profile-directory=Default --app-id=abc"));
    }

    #[test]
    fn reads_chromium_profiles_with_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("Local State");
        std::fs::write(
            &p,
            r#"{"profile":{"info_cache":{
                "Profile 2":{"name":"valenciaj.example","user_name":"b@valenciaj.example"},
                "Default":{"name":"Javier"},
                "Profile 10":{"name":"Otro"},
                "Profile 1":{"name":"valenciaj.example","user_name":""}
            }}}"#,
        )
        .unwrap();
        let profiles = chromium_profiles(&p).unwrap();
        let labels: Vec<_> = profiles.iter().map(|p| p.label.as_str()).collect();
        assert_eq!(
            labels,
            ["Javier", "valenciaj.example (Profile 1)", "valenciaj.example (b@valenciaj.example)", "Otro"]
        );
    }

    #[test]
    fn reads_firefox_profiles() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("profiles.ini");
        std::fs::write(
            &p,
            "[General]\nStartWithLastProfile=1\n\n[Profile1]\nName=default\nIsRelative=1\nPath=a.default\n\n\
             [Profile0]\nName=default-release\nPath=b.default-release\n\n[Install4F96D1932A9F858E]\nDefault=b.default-release\n",
        )
        .unwrap();
        assert_eq!(firefox_profiles(&p).unwrap(), ["default", "default-release"]);
    }

    fn fake_home() -> tempfile::TempDir {
        let home = tempfile::tempdir().unwrap();
        let chrome = home.path().join(".config/google-chrome");
        std::fs::create_dir_all(&chrome).unwrap();
        std::fs::write(
            chrome.join("Local State"),
            r#"{"profile":{"info_cache":{"Default":{"name":"Javier"},"Profile 1":{"name":"Trabajo"}}}}"#,
        )
        .unwrap();
        let ff = home.path().join(".mozilla/firefox");
        std::fs::create_dir_all(&ff).unwrap();
        std::fs::write(ff.join("profiles.ini"), "[Profile0]\nName=default-release\n").unwrap();
        home
    }

    #[test]
    fn builds_catalog_with_overrides_and_instances() {
        let home = fake_home();
        let infos = vec![
            info("firefox", "Firefox", "firefox %u", true),
            info("google-chrome", "Google Chrome", "/usr/bin/google-chrome-stable %U", true),
        ];
        let config = Config {
            entries: vec![
                EntryOverride {
                    id: "google-chrome/Profile 1".into(),
                    label: Some("Curro".into()),
                    hidden: false,
                },
                EntryOverride { id: "firefox".into(), label: None, hidden: true },
                EntryOverride { id: "nope".into(), label: None, hidden: true },
            ],
            instances: vec![InstanceConfig {
                id: "pruebas".into(),
                label: "Chrome pruebas".into(),
                browser: "google-chrome".into(),
                data_dir: Some("~/x".into()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let (cat, warnings) =
            Catalog::build(&infos, &config, None, home.path(), &home.path().join(".config"));
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        let ids: Vec<_> = cat.entries.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["google-chrome/Profile 1", "firefox", "google-chrome/Default", "pruebas"]);

        assert_eq!(cat.entries[0].label, "Curro");
        assert!(cat.entries[1].hidden);
        // Single Firefox profile → plain browser entry.
        assert_eq!(cat.entries[1].target, Target::Default);
        assert!(matches!(cat.entries[3].target, Target::Isolated(_)));
        assert_eq!(cat.visible().count(), 3);
        // Bare browser id resolves even if it has profiles.
        assert_eq!(cat.find("google-chrome").unwrap().target, Target::Default);
        assert!(cat.find("missing").is_none());

        // Preferred browser goes first, then alphabetical.
        let (cat, _) = Catalog::build(
            &infos,
            &Config::default(),
            Some("google-chrome.desktop"),
            home.path(),
            &home.path().join(".config"),
        );
        let ids: Vec<_> = cat.browsers.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, ["google-chrome", "firefox"]);
        let (cat, _) =
            Catalog::build(&infos, &Config::default(), None, home.path(), &home.path().join(".config"));
        let ids: Vec<_> = cat.browsers.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, ["firefox", "google-chrome"]);
    }
}
