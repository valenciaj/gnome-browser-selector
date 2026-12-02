//! GTK application entry point: selector window or preferences.

use std::cell::RefCell;

use gtk::gio;
use gtk::prelude::*;

use crate::browsers::Catalog;
use crate::config::{APP_ID, Config};
use crate::popup::{InitialOptions, Popup};
use crate::prefs::Prefs;

pub enum Mode {
    /// Show the selector for these URLs (an empty string = no URL yet).
    Selector {
        urls: Vec<String>,
        initial: InitialOptions,
        catalog: Catalog,
        config: Config,
    },
    Preferences,
}

pub fn run(mode: Mode) {
    // NON_UNIQUE: every invocation is independent, so several links can
    // be handled at once and the CLI never talks to another process.
    let app =
        adw::Application::builder().application_id(APP_ID).flags(gio::ApplicationFlags::NON_UNIQUE).build();
    let mode = RefCell::new(Some(mode));
    app.connect_activate(move |app| match mode.borrow_mut().take() {
        Some(Mode::Selector { urls, initial, catalog, config }) => {
            Popup::new(app, urls, initial, catalog, config);
        }
        Some(Mode::Preferences) => {
            Prefs::show(app, || {});
        }
        None => {}
    });
    app.run_with_args::<&str>(&[]);
}
