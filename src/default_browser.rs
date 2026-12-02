//! Registering the selector as the default web browser (and undoing it).

use anyhow::{Context, Result, bail};
use gtk::gio;
use gtk::gio::prelude::*;

use crate::config::{APP_ID, config_dir};

/// MIME types a default browser handles in GNOME (same set `xdg-settings`
/// uses for `default-web-browser`).
pub const MIME_TYPES: &[&str] =
    &["x-scheme-handler/http", "x-scheme-handler/https", "text/html", "application/xhtml+xml"];

fn desktop_id() -> String {
    format!("{APP_ID}.desktop")
}

fn previous_file() -> std::path::PathBuf {
    config_dir().join("previous-default-browser")
}

/// Current default handler for https, as a desktop id.
pub fn current_default() -> Option<String> {
    gio::AppInfo::default_for_type("x-scheme-handler/https", false)
        .and_then(|a| a.id())
        .map(|s| s.to_string())
}

/// The default browser saved by `set_default`, if any.
pub fn previous_default() -> Option<String> {
    let s = std::fs::read_to_string(previous_file()).ok()?;
    Some(s.trim().to_string()).filter(|s| !s.is_empty())
}

/// The browser the user normally uses: the current default, or the one
/// that was default before the selector took over.
pub fn usual_browser() -> Option<String> {
    match current_default() {
        Some(id) if id != desktop_id() => Some(id),
        _ => previous_default(),
    }
}

pub fn is_default() -> bool {
    current_default().as_deref() == Some(desktop_id().as_str())
}

fn set_default_to(id: &str) -> Result<()> {
    let app = gio_unix::DesktopAppInfo::new(id)
        .with_context(|| tr!("\"{id}\" is not among the installed applications", id = id))?;
    for mime in MIME_TYPES {
        app.set_as_default_for_type(mime)
            .with_context(|| tr!("could not associate {mime} with {id}", mime = mime, id = id))?;
    }
    Ok(())
}

/// Makes the selector the default browser, remembering the previous one.
pub fn set_default() -> Result<String> {
    let ours = desktop_id();
    if is_default() {
        return Ok(format!("{ours} (ya lo era)"));
    }
    if let Some(prev) = current_default().filter(|p| *p != ours) {
        std::fs::create_dir_all(config_dir())?;
        std::fs::write(previous_file(), &prev)?;
    }
    set_default_to(&ours).context(tr!("have you run \"make install\"?"))?;
    Ok(ours)
}

/// Restores the browser that was the default before `set_default`.
pub fn unset_default() -> Result<String> {
    let prev = std::fs::read_to_string(previous_file()).unwrap_or_default();
    let prev = prev.trim();
    if prev.is_empty() {
        bail!(
            tr!("the previous browser is unknown; choose one in Settings → Apps → \
                 Default Apps")
            .to_string()
        );
    }
    set_default_to(prev)?;
    let _ = std::fs::remove_file(previous_file());
    Ok(prev.to_string())
}
