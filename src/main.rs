// Declared first so that `tr!` is visible in every other module.
#[macro_use]
mod i18n;

mod app;
mod browsers;
mod config;
mod default_browser;
mod launch;
mod popup;
mod prefs;
mod rules;
mod tray;
mod urlutil;

use std::process::ExitCode;

use clap::{CommandFactory, FromArgMatches, Parser};

use browsers::Catalog;
use config::{Config, OpenIn};
use launch::LaunchOptions;

// Doc comments below are the English help texts and also the msgids that
// `po/*.po` translate (see `command()`).

/// Choose which browser, profile or instance opens each link.
#[derive(Parser, Debug)]
#[command(
    name = "gnome-browser-selector",
    version,
    about,
    long_about = None,
    disable_help_flag = true,
    disable_version_flag = true
)]
struct Cli {
    /// URLs, domains ("example.com") or local files to open
    #[arg(value_name = "URL")]
    urls: Vec<String>,

    /// Always show the selector, ignoring the rules
    #[arg(short, long)]
    ask: bool,

    /// Open directly with this entry (see --list), without rules or selector
    #[arg(short, long, value_name = "ID", conflicts_with = "ask")]
    browser: Option<String>,

    /// Open in private / incognito mode
    #[arg(short, long)]
    private: bool,

    /// Open in a new window
    #[arg(short = 'w', long, conflicts_with = "new_tab")]
    new_window: bool,

    /// Open in a new tab
    #[arg(short = 't', long)]
    new_tab: bool,

    /// Show what would happen (matching rule and command) without opening anything
    #[arg(short = 'n', long)]
    dry_run: bool,

    /// List the available browsers, profiles and instances
    #[arg(short, long, exclusive = true)]
    list: bool,

    /// Make the selector the default web browser
    #[arg(long, exclusive = true)]
    set_default: bool,

    /// Restore the previous default web browser
    #[arg(long, exclusive = true)]
    unset_default: bool,

    /// Show the path of the configuration file
    #[arg(long, exclusive = true)]
    config_path: bool,

    /// Open the preferences window
    #[arg(long, exclusive = true)]
    preferences: bool,

    /// Show the icon in the top bar (replaces a running one)
    #[arg(long, exclusive = true)]
    tray: bool,

    /// Print help
    #[arg(short, long, action = clap::ArgAction::Help)]
    help: Option<bool>,

    /// Print version
    #[arg(short = 'V', long, action = clap::ArgAction::Version)]
    version: Option<bool>,
}

/// What an invocation does, decided before touching GTK or the config.
#[derive(Debug, PartialEq, Eq)]
enum Action {
    ConfigPath,
    SetDefault,
    UnsetDefault,
    List,
    Preferences,
    Tray,
    /// Open URLs (rules, `--browser` or the selector).
    Open,
}

impl Cli {
    fn action(&self) -> Action {
        if self.config_path {
            Action::ConfigPath
        } else if self.set_default {
            Action::SetDefault
        } else if self.unset_default {
            Action::UnsetDefault
        } else if self.list {
            Action::List
        } else if self.tray {
            Action::Tray
        } else if self.preferences || (self.urls.is_empty() && !self.ask && !self.dry_run) {
            // No URLs and nothing else to do (e.g. started from the app grid).
            Action::Preferences
        } else {
            Action::Open
        }
    }

    /// Options forced from the command line (override the rule's).
    fn forced_open_in(&self) -> Option<OpenIn> {
        if self.new_window {
            Some(OpenIn::Window)
        } else if self.new_tab {
            Some(OpenIn::Tab)
        } else {
            None
        }
    }
}

/// The CLI definition with help texts in the user's language.
fn command() -> clap::Command {
    let cmd = Cli::command();
    let about = cmd.get_about().map(|a| i18n::tr(&a.to_string()).to_string()).unwrap_or_default();
    cmd.about(about)
        .help_template(format!("{{about}}\n\n{} {{usage}}\n\n{{all-args}}", tr!("Usage:")))
        .mut_args(|a| {
            let heading = if a.is_positional() { tr!("Arguments") } else { tr!("Options") };
            let a = a.help_heading(heading);
            match a.get_help().map(|h| i18n::tr(&h.to_string()).to_string()) {
                Some(help) => a.help(help),
                None => a,
            }
        })
}

/// Help texts of the CLI, for the translation completeness test.
#[cfg(test)]
pub fn cli_help_msgids() -> Vec<String> {
    let cmd = Cli::command();
    cmd.get_about()
        .map(|a| a.to_string())
        .into_iter()
        .chain(cmd.get_arguments().filter_map(|a| a.get_help().map(|h| h.to_string())))
        .collect()
}

fn error(msg: impl std::fmt::Display) {
    eprintln!("{}: {msg}", tr!("error"));
}

fn warning(msg: impl std::fmt::Display) {
    eprintln!("{}: {msg}", tr!("warning"));
}

/// A "Label: value" line for `--dry-run`, aligned.
fn field(label: &str, value: impl std::fmt::Display) {
    println!("{:<10}{value}", format!("{label}:"));
}

fn main() -> ExitCode {
    let cli = Cli::from_arg_matches(&command().get_matches()).unwrap_or_else(|e| e.exit());

    let action = cli.action();
    if action == Action::ConfigPath {
        println!("{}", config::config_path().display());
        return ExitCode::SUCCESS;
    }
    // Wayland, X11, or a GDK backend chosen explicitly (e.g. Broadway).
    let has_display = ["WAYLAND_DISPLAY", "DISPLAY", "BROADWAY_DISPLAY", "GDK_BACKEND"]
        .iter()
        .any(|v| std::env::var_os(v).is_some());
    if action == Action::Preferences {
        if !has_display {
            error(tr!("no graphical session to show the preferences (see --help)"));
            return ExitCode::FAILURE;
        }
        app::run(app::Mode::Preferences);
        return ExitCode::SUCCESS;
    }
    if action == Action::Tray {
        return match tray::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                error(format!("{e:#}"));
                ExitCode::FAILURE
            }
        };
    }
    if matches!(action, Action::SetDefault | Action::UnsetDefault) {
        let result = if action == Action::SetDefault {
            default_browser::set_default().map(|id| tr!("Default browser: {id}", id = id))
        } else {
            default_browser::unset_default().map(|id| tr!("Default browser restored: {id}", id = id))
        };
        return match result {
            Ok(msg) => {
                println!("{msg}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                error(format!("{e:#}"));
                ExitCode::FAILURE
            }
        };
    }

    let mut warnings = Vec::new();
    let config = Config::load().unwrap_or_else(|e| {
        warnings.push(tr!("{error}; using the default configuration", error = format!("{e:#}")));
        Config::default()
    });
    let (catalog, w) = Catalog::discover(&config, default_browser::usual_browser().as_deref());
    warnings.extend(w);
    let (rules, w) = rules::compile_all(&config.rules);
    warnings.extend(w);
    for w in &warnings {
        warning(w);
    }

    if action == Action::List {
        print_list(&catalog);
        return ExitCode::SUCCESS;
    }

    let mut failed = false;
    let mut pending: Vec<String> = Vec::new();

    let urls: Vec<String> = cli
        .urls
        .iter()
        .filter_map(|arg| match urlutil::normalize_arg(arg) {
            Ok(u) if config.general.strip_tracking => Some(urlutil::strip_tracking(&u)),
            Ok(u) => Some(u),
            Err(e) => {
                error(e);
                failed = true;
                None
            }
        })
        .collect();

    for url in &urls {
        // 1. Explicit entry from the command line.
        if let Some(id) = &cli.browser {
            let Some(entry) = catalog.find(id) else {
                error(tr!("entry \"{id}\" not found (see --list)", id = id));
                failed = true;
                continue;
            };
            let opts =
                LaunchOptions { private: cli.private, open_in: cli.forced_open_in().unwrap_or_default() };
            if cli.dry_run {
                field(tr!("URL"), url);
                field(tr!("Source"), format!("--browser {id}"));
            }
            failed |= !run(&entry, url, opts, cli.dry_run);
            continue;
        }

        // 2. Rules.
        if !cli.ask {
            let matched =
                rules.iter().filter(|r| r.matches(url)).find_map(|r| match catalog.find(&r.config.entry) {
                    Some(e) => Some((r, e)),
                    None => {
                        warning(tr!("rule {rule}: the entry does not exist; ignored", rule = r.describe()));
                        None
                    }
                });
            if let Some((rule, entry)) = matched {
                let opts = LaunchOptions {
                    private: rule.config.private || cli.private,
                    open_in: cli.forced_open_in().unwrap_or(rule.config.open_in),
                };
                if cli.dry_run {
                    field(tr!("URL"), url);
                    field(tr!("Rule"), rule.describe());
                }
                failed |= !run(&entry, url, opts, cli.dry_run);
                continue;
            }
        }

        // 3. Selector.
        if cli.dry_run {
            field(tr!("URL"), url);
            field(tr!("Rule"), tr!("none → the selector would be shown"));
            println!();
        } else {
            pending.push(url.clone());
        }
    }

    // `--ask` without URLs: empty selector to type or paste one.
    if cli.urls.is_empty() && !cli.dry_run {
        pending.push(String::new());
    }

    if !pending.is_empty() {
        if !has_display {
            error(tr!("no graphical session to show the selector; use --browser ID or define a rule"));
            return ExitCode::FAILURE;
        }
        let initial = popup::InitialOptions { private: cli.private, new_window: cli.new_window, warnings };
        app::run(app::Mode::Selector { urls: pending, initial, catalog, config });
    }

    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

/// Builds and (unless `dry_run`) spawns the command. Returns success.
fn run(entry: &browsers::Entry, url: &str, opts: LaunchOptions, dry_run: bool) -> bool {
    let argv = match launch::build_command(entry, Some(url), opts) {
        Ok(a) => a,
        Err(e) => {
            error(format!("{e:#}"));
            return false;
        }
    };
    if dry_run {
        field(tr!("Entry"), format!("{} ({})", entry.id, entry.label));
        field(tr!("Command"), launch::display_argv(&argv));
        println!();
        return true;
    }
    // Forward the activation token we were launched with (if any) so the
    // browser window can take focus on Wayland.
    let token = std::env::var("XDG_ACTIVATION_TOKEN").ok();
    match launch::prepare(entry).and_then(|()| launch::spawn(&argv, token.as_deref())) {
        Ok(()) => true,
        Err(e) => {
            error(format!("{e:#}"));
            false
        }
    }
}

fn print_list(catalog: &Catalog) {
    let width = catalog.entries.iter().map(|e| e.id.chars().count()).max().unwrap_or(2).max(2);
    println!("{:width$}  {}", "ID", tr!("NAME"));
    for e in &catalog.entries {
        let mut line = format!("{:width$}  {}", e.id, e.label);
        if let Some(sub) = &e.subtitle {
            line.push_str(&format!(" — {sub}"));
        }
        if e.hidden {
            line.push_str(&format!("  ({})", tr!("hidden")));
        }
        println!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(args: &[&str]) -> Action {
        let argv = std::iter::once("gnome-browser-selector").chain(args.iter().copied());
        Cli::try_parse_from(argv).unwrap().action()
    }

    #[test]
    fn actions() {
        assert_eq!(action(&[]), Action::Preferences);
        assert_eq!(action(&["--preferences"]), Action::Preferences);
        assert_eq!(action(&["--set-default"]), Action::SetDefault);
        assert_eq!(action(&["--unset-default"]), Action::UnsetDefault);
        assert_eq!(action(&["--config-path"]), Action::ConfigPath);
        assert_eq!(action(&["--list"]), Action::List);
        assert_eq!(action(&["--tray"]), Action::Tray);
        assert_eq!(action(&["--ask"]), Action::Open);
        assert_eq!(action(&["https://a.com"]), Action::Open);
        assert_eq!(action(&["-n", "a.com"]), Action::Open);
        assert_eq!(action(&["-p", "-b", "x", "a.com"]), Action::Open);
    }

    #[test]
    fn exclusive_flags() {
        let parse = |args: &[&str]| {
            Cli::try_parse_from(std::iter::once("gnome-browser-selector").chain(args.iter().copied()))
        };
        assert!(parse(&["--set-default", "a.com"]).is_err());
        assert!(parse(&["--list", "--preferences"]).is_err());
        assert!(parse(&["--tray", "a.com"]).is_err());
        assert!(parse(&["--ask", "-b", "x"]).is_err());
    }
}
