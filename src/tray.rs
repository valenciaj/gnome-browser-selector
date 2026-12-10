//! Icon in the top bar (a StatusNotifierItem, shown by GNOME's AppIndicator
//! extension) to open a typed or copied link, or the preferences.
//!
//! It runs as its own small process (`--tray`) without GTK: every menu item
//! starts a new `gnome-browser-selector` with the right options. Whether it
//! starts at login is an XDG autostart file, which is also what the
//! preferences switch changes; the running icon quits when it is disabled.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use gtk::{gio, glib};
use ksni::blocking::TrayMethods;
use ksni::menu::{MenuItem, StandardItem};

use crate::config::APP_ID;
use crate::launch;

const AUTOSTART_TEMPLATE: &str = include_str!("../data/es.valenciaj.BrowserSelector-tray.desktop.in");
const ENABLED_LINE: &str = "X-GNOME-Autostart-enabled=true";
const DISABLED_LINE: &str = "X-GNOME-Autostart-enabled=false";

/// Set by "Hide Icon"; the main loop then shuts the icon down.
static QUIT: AtomicBool = AtomicBool::new(false);

// --- Autostart -----------------------------------------------------------------

pub fn autostart_path() -> PathBuf {
    glib::user_config_dir().join("autostart").join(format!("{APP_ID}-tray.desktop"))
}

/// Whether the icon starts at login.
pub fn autostart_enabled() -> bool {
    std::fs::read_to_string(autostart_path()).is_ok_and(|s| is_enabled(&s))
}

fn is_enabled(desktop_file: &str) -> bool {
    !desktop_file
        .lines()
        .map(str::trim)
        .any(|l| l.eq_ignore_ascii_case(DISABLED_LINE) || l.eq_ignore_ascii_case("Hidden=true"))
}

/// Turns starting at login on or off. The file is kept when disabled (as
/// GNOME Tweaks does) so that `make install` doesn't turn it back on.
pub fn set_autostart(enabled: bool) -> Result<()> {
    let path = autostart_path();
    let exe = std::env::current_exe().context(tr!("could not find the program's path"))?;
    let content = autostart_file(&exe, enabled);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| tr!("could not create {path}", path = dir.display()))?;
    }
    std::fs::write(&path, content).with_context(|| tr!("could not write {path}", path = path.display()))
}

fn autostart_file(exe: &Path, enabled: bool) -> String {
    let bindir = exe.parent().unwrap_or(Path::new("/usr/bin"));
    let content = AUTOSTART_TEMPLATE.replace("@BINDIR@", &bindir.to_string_lossy());
    if enabled { content } else { content.replace(ENABLED_LINE, DISABLED_LINE) }
}

/// Starts the icon now (replacing a running one).
pub fn start() -> Result<()> {
    let exe = std::env::current_exe().context(tr!("could not find the program's path"))?;
    launch::spawn(&[exe.to_string_lossy().into_owned(), "--tray".into()], None)
}

/// Whether something can show the icon (GNOME needs the AppIndicator
/// extension).
pub fn host_available() -> bool {
    #[cfg(feature = "screenshots")]
    if std::env::var_os("GBS_SHOT_TRAY_HOST").is_some() {
        return true;
    }
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else { return false };
    bus.call_sync(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "NameHasOwner",
        Some(&("org.kde.StatusNotifierWatcher",).into()),
        Some(glib::VariantTy::new("(b)").unwrap()),
        gio::DBusCallFlags::NONE,
        1000,
        gio::Cancellable::NONE,
    )
    .ok()
    .and_then(|v| v.get::<(bool,)>())
    .is_some_and(|(owned,)| owned)
}

// --- The icon --------------------------------------------------------------------

struct Tray {
    /// Resolved at start: after `make install` replaces the binary,
    /// /proc/self/exe would point to "… (deleted)".
    exe: String,
    /// Where the installed icons are, for hosts that don't look in ~/.local.
    icon_theme_path: String,
}

impl Tray {
    fn run_selector(&self, args: &[&str]) {
        let argv: Vec<String> =
            std::iter::once(self.exe.clone()).chain(args.iter().map(|a| a.to_string())).collect();
        if let Err(e) = launch::spawn(&argv, activation_token().as_deref()) {
            eprintln!("{}: {e:#}", tr!("error"));
        }
    }
}

/// The XDG activation token the shell sent with the click, so that the new
/// window gets the focus. It may arrive just after the click.
fn activation_token() -> Option<String> {
    let deadline = Instant::now() + Duration::from_millis(50);
    loop {
        if let Some(t) = ksni::current_xdg_activation_token() {
            return Some(t);
        }
        if Instant::now() > deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "gnome-browser-selector".into()
    }

    fn title(&self) -> String {
        tr!("Browser Selector").into()
    }

    fn icon_name(&self) -> String {
        format!("{APP_ID}-symbolic")
    }

    fn icon_theme_path(&self) -> String {
        self.icon_theme_path.clone()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: tr!("Browser Selector").into(),
            description: tr!("Open a link or the preferences").into(),
            ..Default::default()
        }
    }

    // Double click (left click shows the menu in GNOME).
    fn activate(&mut self, _x: i32, _y: i32) {
        self.run_selector(&["--ask"]);
    }

    // Middle click.
    fn secondary_activate(&mut self, _x: i32, _y: i32) {
        self.run_selector(&["--ask"]);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem {
                label: tr!("_Open a Link…").into(),
                icon_name: "web-browser-symbolic".into(),
                activate: Box::new(|t: &mut Self| t.run_selector(&["--ask"])),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: tr!("_Preferences").into(),
                icon_name: "emblem-system-symbolic".into(),
                activate: Box::new(|t: &mut Self| t.run_selector(&["--preferences"])),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: tr!("_Hide Icon").into(),
                activate: Box::new(|_: &mut Self| {
                    if let Err(e) = set_autostart(false) {
                        eprintln!("{}: {e:#}", tr!("error"));
                    }
                    QUIT.store(true, Ordering::SeqCst);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            // Information only: it does nothing.
            StandardItem {
                label: tr!("Version {version}", version = env!("CARGO_PKG_VERSION")),
                enabled: false,
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// Runs the icon until it is hidden, disabled in the preferences or
/// replaced by another `--tray`.
pub fn run() -> Result<()> {
    let _lock = take_over()?;

    let exe = std::env::current_exe().context(tr!("could not find the program's path"))?;
    // <prefix>/bin/gnome-browser-selector → <prefix>/share/icons
    let icon_theme_path = exe
        .parent()
        .and_then(Path::parent)
        .map(|p| p.join("share/icons"))
        .filter(|p| p.is_dir())
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tray = Tray { exe: exe.to_string_lossy().into_owned(), icon_theme_path };
    // Wait for the top bar instead of failing: at login it may not be ready
    // yet, and GNOME turns extensions off while the screen is locked.
    if !host_available() {
        eprintln!(
            "{}: {}",
            tr!("warning"),
            tr!("the top bar cannot show icons yet; in GNOME it needs the AppIndicator extension")
        );
    }
    let handle = tray
        .assume_sni_available(true)
        .spawn()
        .map_err(|e| anyhow::anyhow!(tr!("could not create the top bar icon: {error}", error = e)))?;

    let mut was_enabled = autostart_enabled();
    loop {
        std::thread::sleep(Duration::from_millis(500));
        if handle.is_closed() {
            break;
        }
        let enabled = autostart_enabled();
        if QUIT.load(Ordering::SeqCst) || (was_enabled && !enabled) {
            handle.shutdown().wait();
            break;
        }
        was_enabled = enabled;
    }
    Ok(())
}

/// Makes this the only running icon: asks the previous one (if any) to quit
/// and takes the lock. The lock goes away with the process.
fn take_over() -> Result<File> {
    let path = glib::user_runtime_dir().join("gnome-browser-selector-tray.pid");
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .with_context(|| tr!("could not open {path}", path = path.display()))?;
    let try_lock = |f: &File| {
        // SAFETY: plain flock(2) on a file descriptor we own.
        unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) == 0 }
    };
    if !try_lock(&file) {
        let mut pid = String::new();
        file.read_to_string(&mut pid).ok();
        if let Ok(pid) = pid.trim().parse::<i32>()
            && pid > 0
        {
            // SAFETY: sending a signal has no memory-safety implications.
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
        let deadline = Instant::now() + Duration::from_secs(3);
        while !try_lock(&file) {
            if Instant::now() > deadline {
                bail!(tr!("another top bar icon is running and did not quit"));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    file.set_len(0)?;
    file.rewind()?;
    write!(file, "{}", std::process::id())?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_file_contents() {
        let on = autostart_file(Path::new("/home/u/.local/bin/gnome-browser-selector"), true);
        assert!(on.contains("Exec=/home/u/.local/bin/gnome-browser-selector --tray\n"));
        assert!(is_enabled(&on));
        let off = autostart_file(Path::new("/usr/bin/gnome-browser-selector"), false);
        assert!(off.contains(DISABLED_LINE));
        assert!(!is_enabled(&off));
        assert!(!is_enabled("[Desktop Entry]\nHidden=true\n"));
        assert!(is_enabled("[Desktop Entry]\nExec=x\n"));
    }
}
