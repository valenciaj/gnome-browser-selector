mod app;
mod browsers;
mod config;
mod default_browser;
mod launch;
mod popup;
mod prefs;
mod rules;
mod urlutil;

use std::process::ExitCode;

use clap::Parser;

use browsers::Catalog;
use config::{Config, OpenIn};
use launch::LaunchOptions;

/// Elige con qué navegador, perfil o instancia se abre cada enlace.
///
/// Cada URL se compara con las reglas de la configuración; si ninguna
/// coincide se muestra el selector. Sin URL se abren las preferencias
/// (o el selector vacío con --ask).
#[derive(Parser, Debug)]
#[command(name = "gnome-browser-selector", version, about, long_about = None)]
struct Cli {
    /// URLs, dominios («example.com») o ficheros locales a abrir.
    #[arg(value_name = "URL")]
    urls: Vec<String>,

    /// Mostrar siempre el selector, ignorando las reglas.
    #[arg(short, long)]
    ask: bool,

    /// Abrir directamente con esta entrada (ver --list), sin reglas ni selector.
    #[arg(short, long, value_name = "ID", conflicts_with = "ask")]
    browser: Option<String>,

    /// Abrir en modo privado / incógnito.
    #[arg(short, long)]
    private: bool,

    /// Abrir en una ventana nueva.
    #[arg(short = 'w', long, conflicts_with = "new_tab")]
    new_window: bool,

    /// Abrir en una pestaña nueva.
    #[arg(short = 't', long)]
    new_tab: bool,

    /// Mostrar qué se haría (regla aplicada y orden) sin abrir nada.
    #[arg(short = 'n', long)]
    dry_run: bool,

    /// Listar navegadores, perfiles e instancias disponibles.
    #[arg(short, long, exclusive = true)]
    list: bool,

    /// Registrar el selector como navegador predeterminado.
    #[arg(long, exclusive = true)]
    set_default: bool,

    /// Restaurar el navegador predeterminado anterior.
    #[arg(long, exclusive = true)]
    unset_default: bool,

    /// Mostrar la ruta del fichero de configuración.
    #[arg(long, exclusive = true)]
    config_path: bool,

    /// Abrir la ventana de preferencias.
    #[arg(long, exclusive = true)]
    preferences: bool,
}

/// What an invocation does, decided before touching GTK or the config.
#[derive(Debug, PartialEq, Eq)]
enum Action {
    ConfigPath,
    SetDefault,
    UnsetDefault,
    List,
    Preferences,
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

fn main() -> ExitCode {
    let cli = Cli::parse();

    let action = cli.action();
    if action == Action::ConfigPath {
        println!("{}", config::config_path().display());
        return ExitCode::SUCCESS;
    }
    let has_display = std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_some();
    if action == Action::Preferences {
        if !has_display {
            eprintln!("error: no hay sesión gráfica para mostrar las preferencias (ver --help)");
            return ExitCode::FAILURE;
        }
        app::run(app::Mode::Preferences);
        return ExitCode::SUCCESS;
    }
    if matches!(action, Action::SetDefault | Action::UnsetDefault) {
        let result = if action == Action::SetDefault {
            default_browser::set_default().map(|id| format!("Navegador predeterminado: {id}"))
        } else {
            default_browser::unset_default().map(|id| format!("Navegador predeterminado restaurado: {id}"))
        };
        return match result {
            Ok(msg) => {
                println!("{msg}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e:#}");
                ExitCode::FAILURE
            }
        };
    }

    let mut warnings = Vec::new();
    let config = Config::load().unwrap_or_else(|e| {
        warnings.push(format!("{e:#}; se usa la configuración por defecto"));
        Config::default()
    });
    let (catalog, w) = Catalog::discover(&config, default_browser::usual_browser().as_deref());
    warnings.extend(w);
    let (rules, w) = rules::compile_all(&config.rules);
    warnings.extend(w);
    for w in &warnings {
        eprintln!("aviso: {w}");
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
                eprintln!("error: {e}");
                failed = true;
                None
            }
        })
        .collect();

    for url in &urls {
        // 1. Explicit entry from the command line.
        if let Some(id) = &cli.browser {
            let Some(entry) = catalog.find(id) else {
                eprintln!("error: entrada «{id}» no encontrada (ver --list)");
                failed = true;
                continue;
            };
            let opts =
                LaunchOptions { private: cli.private, open_in: cli.forced_open_in().unwrap_or_default() };
            if cli.dry_run {
                println!("URL:    {url}\nOrigen: --browser {id}");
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
                        eprintln!("aviso: regla {}: la entrada no existe; se ignora", r.describe());
                        None
                    }
                });
            if let Some((rule, entry)) = matched {
                let opts = LaunchOptions {
                    private: rule.config.private || cli.private,
                    open_in: cli.forced_open_in().unwrap_or(rule.config.open_in),
                };
                if cli.dry_run {
                    println!("URL:    {url}\nRegla:  {}", rule.describe());
                }
                failed |= !run(&entry, url, opts, cli.dry_run);
                continue;
            }
        }

        // 3. Selector.
        if cli.dry_run {
            println!("URL:    {url}\nRegla:  ninguna → se mostraría el selector\n");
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
            eprintln!(
                "error: no hay sesión gráfica para mostrar el selector; usa --browser ID o define una regla"
            );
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
            eprintln!("error: {e:#}");
            return false;
        }
    };
    if dry_run {
        println!("Entrada: {} ({})\nOrden:  {}\n", entry.id, entry.label, launch::display_argv(&argv));
        return true;
    }
    // Forward the activation token we were launched with (if any) so the
    // browser window can take focus on Wayland.
    let token = std::env::var("XDG_ACTIVATION_TOKEN").ok();
    match launch::prepare(entry).and_then(|()| launch::spawn(&argv, token.as_deref())) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("error: {e:#}");
            false
        }
    }
}

fn print_list(catalog: &Catalog) {
    let width = catalog.entries.iter().map(|e| e.id.chars().count()).max().unwrap_or(2).max(2);
    println!("{:width$}  NOMBRE", "ID");
    for e in &catalog.entries {
        let mut line = format!("{:width$}  {}", e.id, e.label);
        if let Some(sub) = &e.subtitle {
            line.push_str(&format!(" — {sub}"));
        }
        if e.hidden {
            line.push_str("  (oculto)");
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
        assert!(parse(&["--ask", "-b", "x"]).is_err());
    }
}
