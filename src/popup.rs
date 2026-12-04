//! The selector window.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::browsers::{Catalog, Entry, Target};
use crate::config::{self, Config, OpenIn, RuleConfig, RuleKind};
use crate::launch::{self, LaunchOptions};
use crate::rules;
use crate::urlutil;

pub struct InitialOptions {
    pub private: bool,
    pub new_window: bool,
    /// Messages to show once the window is up (config errors…).
    pub warnings: Vec<String>,
}

pub struct Popup {
    window: adw::ApplicationWindow,
    title: adw::WindowTitle,
    toasts: adw::ToastOverlay,
    url_row: adw::EntryRow,
    clean_button: gtk::Button,
    list: gtk::ListBox,
    scrolled: gtk::ScrolledWindow,
    empty_page: adw::StatusPage,
    private_row: adw::SwitchRow,
    window_row: adw::SwitchRow,
    remember_row: adw::SwitchRow,
    /// What to remember: the domain or a URL prefix.
    scope_row: adw::ComboRow,
    remember_options: RefCell<Vec<(RuleKind, String)>>,
    entries: RefCell<Vec<Entry>>,
    queue: RefCell<VecDeque<String>>,
    total: usize,
    position: Cell<usize>,
    initial: InitialOptions,
    remember_by_default: Cell<bool>,
    strip_tracking: Cell<bool>,
    /// The current URL is empty: offer the one in the clipboard once the
    /// window has the focus (Wayland only lets focused windows read it).
    clipboard_pending: Cell<bool>,
}

impl Popup {
    /// Shows the selector for each URL in turn (an empty string means "no
    /// URL yet"); the window closes after the last one.
    pub fn new(
        app: &adw::Application,
        urls: Vec<String>,
        initial: InitialOptions,
        catalog: Catalog,
        config: Config,
    ) -> Rc<Self> {
        let entries: Vec<Entry> = catalog.visible().cloned().collect();

        let prefs_button = gtk::Button::builder()
            .icon_name("emblem-system-symbolic")
            .tooltip_text(tr!("Preferences (Ctrl+,)"))
            .build();
        let title = adw::WindowTitle::new(tr!("Open Link"), "");
        let copy_button = gtk::Button::builder()
            .icon_name("edit-copy-symbolic")
            .tooltip_text(tr!("Copy link and close (Ctrl+C)"))
            .build();
        let header = adw::HeaderBar::builder().title_widget(&title).build();
        header.pack_start(&prefs_button);
        header.pack_end(&copy_button);

        // URL.
        let url_row = adw::EntryRow::builder().title(tr!("Link")).build();
        let clean_button = gtk::Button::builder()
            .icon_name("edit-clear-all-symbolic")
            .tooltip_text(tr!("Remove tracking parameters"))
            .valign(gtk::Align::Center)
            .css_classes(["flat"])
            .build();
        url_row.add_suffix(&clean_button);
        let url_list = boxed_list();
        url_list.append(&url_row);

        // Browsers.
        let list = boxed_list();
        list.set_selection_mode(gtk::SelectionMode::None);
        let scrolled = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(500)
            .child(&list)
            .build();

        // Options.
        let private_row = switch_row(tr!("_Private / incognito mode"));
        let window_row = switch_row(tr!("Open in a _new window"));
        let remember_row = switch_row(tr!("_Remember this choice"));
        let scope_row =
            adw::ComboRow::builder().title(tr!("_Apply to")).use_underline(true).use_markup(false).build();
        let options = boxed_list();
        options.append(&private_row);
        options.append(&window_row);
        options.append(&remember_row);
        options.append(&scope_row);

        let body = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(12)
            .margin_top(6)
            .margin_bottom(12)
            .margin_start(12)
            .margin_end(12)
            .build();
        let empty_page = adw::StatusPage::builder()
            .icon_name("web-browser-symbolic")
            .title(tr!("No Browsers"))
            .description(tr!("No visible browser was found. Check the preferences."))
            .build();
        body.append(&url_list);
        body.append(&empty_page);
        body.append(&scrolled);
        body.append(&options);

        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(&body));
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&toolbar));

        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title(tr!("Open Link"))
            .default_width(480)
            .content(&toasts)
            .build();

        let total = urls.len();
        let popup = Rc::new(Popup {
            window,
            title,
            toasts,
            url_row,
            clean_button,
            list,
            scrolled,
            empty_page,
            private_row,
            window_row,
            remember_row,
            scope_row,
            remember_options: RefCell::new(Vec::new()),
            entries: RefCell::new(entries),
            queue: RefCell::new(urls.into()),
            total,
            position: Cell::new(0),
            remember_by_default: Cell::new(config.general.remember_by_default),
            strip_tracking: Cell::new(config.general.strip_tracking),
            clipboard_pending: Cell::new(false),
            initial,
        });
        popup.fill_list();
        popup.connect_signals(&copy_button, &prefs_button);
        for w in &popup.initial.warnings {
            popup.toast(w);
        }
        popup.advance();
        popup
    }

    fn fill_list(&self) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        let entries = self.entries.borrow();
        for (i, e) in entries.iter().enumerate() {
            self.list.append(&entry_row(i, e));
        }
        self.empty_page.set_visible(entries.is_empty());
        self.scrolled.set_visible(!entries.is_empty());
    }

    /// Reloads configuration and browsers (after editing preferences).
    fn reload(&self) {
        let config = Config::load().unwrap_or_else(|e| {
            self.toast(&format!("{e:#}"));
            Config::default()
        });
        let (catalog, _) = crate::browsers::Catalog::load(&config);
        *self.entries.borrow_mut() = catalog.visible().cloned().collect();
        self.remember_by_default.set(config.general.remember_by_default);
        self.strip_tracking.set(config.general.strip_tracking);
        self.fill_list();
        if let Some(row) = self.list.row_at_index(0) {
            gtk::prelude::GtkWindowExt::set_focus(&self.window, Some(&row));
        }
    }

    fn open_preferences(self: &Rc<Self>) {
        let Some(app) = self.window.application().and_downcast::<adw::Application>() else { return };
        let p = self.clone();
        crate::prefs::Prefs::show(&app, move || p.reload());
    }

    fn connect_signals(self: &Rc<Self>, copy_button: &gtk::Button, prefs_button: &gtk::Button) {
        let p = self.clone();
        prefs_button.connect_clicked(move |_| p.open_preferences());

        let p = self.clone();
        self.list.connect_row_activated(move |_, row| p.open(row.index() as usize));

        let p = self.clone();
        copy_button.connect_clicked(move |_| p.copy());

        let p = self.clone();
        self.clean_button.connect_clicked(move |_| {
            let cleaned = urlutil::strip_tracking(&p.url_row.text());
            p.url_row.set_text(&cleaned);
        });

        let p = self.clone();
        self.url_row.connect_changed(move |_| p.url_changed());

        let p = self.clone();
        self.remember_row.connect_active_notify(move |_| p.update_scope_visibility());

        let p = self.clone();
        self.window.connect_is_active_notify(move |w| {
            if w.is_active() {
                p.offer_clipboard();
            }
        });

        // Enter in the URL field moves to the browser list.
        let p = self.clone();
        self.url_row.connect_entry_activated(move |_| {
            if let Some(row) = p.list.row_at_index(0) {
                row.grab_focus();
            }
        });

        let key = gtk::EventControllerKey::new();
        key.set_propagation_phase(gtk::PropagationPhase::Capture);
        let p = self.clone();
        key.connect_key_pressed(move |_, keyval, _, mods| p.key_pressed(keyval, mods));
        // Ctrl+, opens the preferences.
        let p = self.clone();
        let shortcut = gtk::ShortcutController::new();
        shortcut.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string("<Control>comma"),
            Some(gtk::CallbackAction::new(move |_, _| {
                p.open_preferences();
                glib::Propagation::Stop
            })),
        ));
        self.window.add_controller(shortcut);
        self.window.add_controller(key);
    }

    /// Fills an empty URL field with the link in the clipboard, if any.
    fn offer_clipboard(self: &Rc<Self>) {
        if !self.clipboard_pending.replace(false) || !self.url_row.text().is_empty() {
            return;
        }
        let clipboard = WidgetExt::display(&self.window).clipboard();
        #[cfg(feature = "screenshots")]
        if let Ok(text) = std::env::var("GBS_SHOT_CLIPBOARD") {
            clipboard.set_text(&text);
        }
        let p = self.clone();
        glib::spawn_future_local(async move {
            let Ok(Some(text)) = clipboard.read_text_future().await else { return };
            let Some(mut url) = urlutil::url_in_text(&text) else { return };
            // Typed something meanwhile, or moved on.
            if !p.url_row.text().is_empty() || !p.window.is_visible() {
                return;
            }
            if p.strip_tracking.get() {
                url = urlutil::strip_tracking(&url);
            }
            p.url_row.set_text(&url);
            p.url_row.set_title(tr!("Link (from the clipboard)"));
            // Ready to choose with 1–9; Ctrl+L goes back to the field.
            if let Some(row) = p.list.row_at_index(0) {
                gtk::prelude::GtkWindowExt::set_focus(&p.window, Some(&row));
            }
        });
    }

    fn key_pressed(&self, keyval: gtk::gdk::Key, mods: gtk::gdk::ModifierType) -> glib::Propagation {
        use gtk::gdk::{Key, ModifierType};
        let in_text = gtk::prelude::GtkWindowExt::focus(&self.window).is_some_and(|w| w.is::<gtk::Text>());
        let ctrl = mods.contains(ModifierType::CONTROL_MASK);
        let alt = mods.contains(ModifierType::ALT_MASK);

        if keyval == Key::Escape {
            self.advance();
            return glib::Propagation::Stop;
        }
        if ctrl && (keyval == Key::l || keyval == Key::L) {
            self.url_row.grab_focus();
            return glib::Propagation::Stop;
        }
        if ctrl && (keyval == Key::c || keyval == Key::C) {
            let has_selection = in_text && self.url_row.selection_bounds().is_some();
            if !has_selection {
                self.copy();
                return glib::Propagation::Stop;
            }
        }
        if !in_text
            && !ctrl
            && !alt
            && let Some(d) = keyval.to_unicode().and_then(|c| c.to_digit(10))
            && (1..=9).contains(&d)
            && (d as usize) <= self.entries.borrow().len()
        {
            self.open(d as usize - 1);
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }

    fn toast(&self, msg: &str) {
        let t = adw::Toast::new(&glib::markup_escape_text(msg));
        t.set_timeout(6);
        self.toasts.add_toast(t);
    }

    /// Loads the next URL, or closes the window when there are none left.
    fn advance(&self) {
        let Some(url) = self.queue.borrow_mut().pop_front() else {
            self.window.close();
            return;
        };
        self.position.set(self.position.get() + 1);
        self.url_row.set_text(&url);
        self.url_row.set_title(tr!("Link"));
        self.url_row.remove_css_class("error");
        self.private_row.set_active(self.initial.private);
        self.window_row.set_active(self.initial.new_window);
        self.remember_row.set_active(self.remember_by_default.get());
        self.url_changed();

        if !self.window.is_visible() {
            self.window.present();
        }
        // (An empty URL only comes alone, from `--ask` without URLs, so the
        // window is about to be activated.)
        self.clipboard_pending.set(url.is_empty());
        // Focus the list so that 1-9 work right away (the URL field when
        // there is no URL yet).
        let target: Option<gtk::Widget> = if url.is_empty() {
            Some(self.url_row.clone().upcast())
        } else {
            self.list.row_at_index(0).map(|r| r.upcast())
        };
        gtk::prelude::GtkWindowExt::set_focus(&self.window, target.as_ref());
    }

    fn url_changed(&self) {
        let text = self.url_row.text();
        self.url_row.remove_css_class("error");
        self.clean_button.set_visible(urlutil::has_tracking(&text));
        let url = urlutil::normalize_arg(&text).ok();
        let host = url.as_deref().and_then(urlutil::host_of);
        self.update_remember_options(url.as_deref().map(rules::remember_options).unwrap_or_default());
        let mut subtitle = host.unwrap_or_default();
        if self.total > 1 {
            let pos = tr!("{n} of {total}", n = self.position.get(), total = self.total);
            subtitle = if subtitle.is_empty() { pos } else { format!("{subtitle} · {pos}") };
        }
        self.title.set_subtitle(&subtitle);
    }

    fn update_remember_options(&self, options: Vec<(RuleKind, String)>) {
        if *self.remember_options.borrow() != options {
            let labels: Vec<String> = options
                .iter()
                .map(|(kind, pattern)| match kind {
                    RuleKind::Prefix => format!("{pattern}/…"),
                    _ => tr!("All of {domain}", domain = pattern),
                })
                .collect();
            let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
            // Keep the chosen depth while the URL is being edited.
            // (The domain, index 0, when nothing was chosen yet.)
            let selected = match self.scope_row.selected() {
                gtk::INVALID_LIST_POSITION => 0,
                n => n.min(labels.len().saturating_sub(1) as u32),
            };
            self.scope_row.set_model(Some(&gtk::StringList::new(&labels)));
            self.scope_row.set_selected(selected);
        }
        match options.as_slice() {
            [] => self.remember_row.set_visible(false),
            [(_, host)] => {
                self.remember_row.set_title(&tr!("_Remember for {host}", host = host));
                self.remember_row.set_visible(true);
            }
            _ => {
                self.remember_row.set_title(tr!("_Remember this choice"));
                self.remember_row.set_visible(true);
            }
        }
        *self.remember_options.borrow_mut() = options;
        self.update_scope_visibility();
    }

    fn update_scope_visibility(&self) {
        // Based on our own state: `is_visible()` is false until the window
        // is shown.
        let several = self.remember_options.borrow().len() > 1;
        self.scope_row.set_visible(several && self.remember_row.is_active());
    }

    /// The rule kind and pattern chosen to be remembered, if any.
    fn chosen_remember(&self) -> Option<(RuleKind, String)> {
        let options = self.remember_options.borrow();
        if options.is_empty() || !self.remember_row.is_active() {
            return None;
        }
        let i = if options.len() > 1 { self.scope_row.selected() as usize } else { 0 };
        options.get(i).or(options.first()).cloned()
    }

    /// The URL in the field; `Ok(None)` when empty.
    fn current_url(&self) -> Result<Option<String>, String> {
        let text = self.url_row.text();
        let text = text.trim();
        if text.is_empty() {
            return Ok(None);
        }
        urlutil::normalize_arg(text).map(Some).map_err(|e| e.to_string())
    }

    fn open(&self, index: usize) {
        let Some(entry) = self.entries.borrow().get(index).cloned() else { return };
        let entry = &entry;
        let url = match self.current_url() {
            Ok(u) => u,
            Err(e) => {
                self.url_row.add_css_class("error");
                self.toast(&e);
                return;
            }
        };
        let opts = LaunchOptions {
            private: self.private_row.is_active(),
            open_in: if self.window_row.is_active() { OpenIn::Window } else { OpenIn::Default },
        };
        let argv = match launch::build_command(entry, url.as_deref(), opts) {
            Ok(a) => a,
            Err(e) => {
                self.toast(&format!("{e:#}"));
                return;
            }
        };
        let token = self.activation_token(entry);
        if let Err(e) = launch::prepare(entry).and_then(|()| launch::spawn(&argv, token.as_deref())) {
            self.toast(&format!("{e:#}"));
            return;
        }

        if let Some((kind, pattern)) = self.chosen_remember() {
            let rule = RuleConfig {
                name: None,
                kind,
                pattern,
                entry: entry.id.clone(),
                private: opts.private,
                open_in: opts.open_in,
                enabled: true,
            };
            if let Err(e) = config::append_rule(&rule) {
                // The browser is already open; tell the user on stderr.
                eprintln!(
                    "{}: {}",
                    tr!("error"),
                    tr!("could not save the rule: {error}", error = format!("{e:#}"))
                );
            }
        }
        self.advance();
    }

    /// Requests an XDG activation token so the browser window gets focus.
    fn activation_token(&self, entry: &Entry) -> Option<String> {
        let ctx = WidgetExt::display(&self.window).app_launch_context();
        let info = gio_unix::DesktopAppInfo::new(&format!("{}.desktop", entry.browser.id))?;
        ctx.startup_notify_id(Some(&info), &[]).map(|s| s.to_string())
    }

    fn copy(&self) {
        let text = self.url_row.text();
        if text.trim().is_empty() {
            return;
        }
        WidgetExt::display(&self.window).clipboard().set_text(text.trim());
        if self.queue.borrow().is_empty() {
            // Give the compositor's clipboard manager a moment to take over
            // the contents before we exit.
            self.window.set_visible(false);
            let window = self.window.clone();
            glib::timeout_add_local_once(Duration::from_millis(400), move || window.close());
        } else {
            self.advance();
        }
    }
}

fn boxed_list() -> gtk::ListBox {
    gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build()
}

fn switch_row(title: &str) -> adw::SwitchRow {
    adw::SwitchRow::builder().title(title).use_underline(true).use_markup(false).build()
}

fn entry_row(index: usize, e: &Entry) -> adw::ActionRow {
    let mut subtitle = e.subtitle.clone().unwrap_or_default();
    if matches!(e.target, Target::Isolated(_)) {
        if !subtitle.is_empty() {
            subtitle.push_str(" · ");
        }
        subtitle.push_str(tr!("isolated instance"));
    }
    let row = adw::ActionRow::builder()
        .title(&e.label)
        .subtitle(&subtitle)
        .use_markup(false)
        .activatable(true)
        .build();

    let icon = e
        .browser
        .icon
        .as_deref()
        .and_then(|s| gio::Icon::for_string(s).ok())
        .unwrap_or_else(|| gio::ThemedIcon::new("web-browser").upcast());
    let image = gtk::Image::from_gicon(&icon);
    image.set_pixel_size(32);
    row.add_prefix(&image);

    if index < 9 {
        let key = gtk::Label::builder()
            .label((index + 1).to_string())
            .css_classes(["dim-label", "numeric"])
            .tooltip_text(tr!("Press {key} to open", key = index + 1))
            .build();
        row.add_suffix(&key);
    }
    row
}
