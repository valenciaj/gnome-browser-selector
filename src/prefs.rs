//! Preferences dialog: default browser, entries, instances and rules.
//!
//! Every change is saved to the configuration file immediately.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio, glib, graphene};

use crate::browsers::{Catalog, Entry, Family, Target};
use crate::config::{self, APP_ID, Config, EntryOverride, InstanceConfig, OpenIn, RuleConfig, RuleKind};
use crate::default_browser;
use crate::rules::{self, Rule};
use crate::tray;
use crate::urlutil;

/// Which control of a list row should get the focus back after the list is
/// rebuilt.
#[derive(Clone, Copy, PartialEq)]
enum Control {
    Row,
    Switch,
    Up,
    Down,
}

/// Widgets of a reorderable list row.
struct ListRow {
    row: adw::ActionRow,
    switch: Option<gtk::Switch>,
    up: gtk::Button,
    down: gtk::Button,
}

impl ListRow {
    fn focus(&self, control: Control) {
        let target: gtk::Widget = match control {
            Control::Row => self.row.clone().upcast(),
            Control::Switch => self.switch.clone().map_or_else(|| self.row.clone().upcast(), |s| s.upcast()),
            // A disabled button can't take the focus: fall back to the row.
            Control::Up if self.up.is_sensitive() => self.up.clone().upcast(),
            Control::Down if self.down.is_sensitive() => self.down.clone().upcast(),
            _ => self.row.clone().upcast(),
        };
        target.grab_focus();
    }
}

/// Which reorderable list a row belongs to, so that a row can only be
/// dropped on its own list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowList {
    Entries,
    Rules,
}

/// What a dragged row carries: where it comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, glib::Boxed)]
#[boxed_type(name = "BrowserSelectorRowDrag")]
struct RowDrag {
    list: RowList,
    index: usize,
}

pub struct Prefs {
    dialog: adw::PreferencesDialog,
    path: PathBuf,
    config: RefCell<Config>,
    /// Set when the file could not be parsed: editing is then disabled so
    /// that we never overwrite the user's file.
    load_error: Option<String>,
    catalog: RefCell<Catalog>,
    /// Entry labels before overrides, to know which labels are customised.
    default_labels: RefCell<HashMap<String, String>>,

    default_row: adw::ActionRow,
    default_button: gtk::Button,

    entries_group: adw::PreferencesGroup,
    entry_rows: RefCell<Vec<ListRow>>,
    instances_group: adw::PreferencesGroup,
    instance_rows: RefCell<Vec<adw::ActionRow>>,

    rules_group: adw::PreferencesGroup,
    rule_rows: RefCell<Vec<ListRow>>,
    rules_placeholder: adw::ActionRow,
    instances_placeholder: adw::ActionRow,
    test_row: adw::EntryRow,
    test_result: adw::ActionRow,
}

impl Prefs {
    /// Shows the preferences in their own window. `on_closed` runs when
    /// the dialog is closed.
    pub fn show(app: &adw::Application, on_closed: impl Fn() + 'static) -> Rc<Self> {
        let prefs = Self::new();
        // The dialog gets its own window, which GtkApplication doesn't track.
        let hold = RefCell::new(Some(app.hold()));
        prefs.dialog.connect_closed(move |_| {
            hold.borrow_mut().take();
            on_closed();
        });
        #[cfg(feature = "screenshots")]
        if prefs.screenshot_dialog() {
            return prefs;
        }
        #[cfg(feature = "screenshots")]
        prefs.screenshot_page();
        prefs.dialog.present(None::<&gtk::Widget>);
        prefs
    }

    fn new() -> Rc<Self> {
        let path = config::config_path();
        let (config, load_error) = match Config::load_from(&path) {
            Ok(c) => (c, None),
            Err(e) => (Config::default(), Some(format!("{e:#}"))),
        };

        let dialog = adw::PreferencesDialog::builder()
            .title(tr!("Preferences"))
            .search_enabled(true)
            // Room for the four page names without cutting them.
            .content_width(720)
            .build();

        // --- General -------------------------------------------------------
        let general = page("general", tr!("General"), "emblem-system-symbolic");

        if let Some(err) = &load_error {
            let g = group(tr!("The Configuration Cannot Be Edited"), None);
            let row = adw::ActionRow::builder()
                .title(tr!("The file has errors; fix it by hand and reopen the preferences"))
                .subtitle(err)
                .use_markup(false)
                .subtitle_selectable(true)
                .css_classes(["error"])
                .build();
            g.add(&row);
            general.add(&g);
        }

        let g = group(tr!("Default Browser"), None);
        let default_button = gtk::Button::builder().valign(gtk::Align::Center).build();
        let default_row = adw::ActionRow::builder().title(tr!("System default web browser")).build();
        default_row.add_suffix(&default_button);
        g.add(&default_row);
        general.add(&g);

        let g = group(tr!("Selector"), None);
        let strip_row = adw::SwitchRow::builder()
            .title(tr!("Always remove tracking parameters"))
            .subtitle(tr!("utm_*, fbclid, gclid… are removed before applying the rules and opening"))
            .active(config.general.strip_tracking)
            .build();
        let remember_row = adw::SwitchRow::builder()
            .title(tr!("Tick \"Remember this choice\" by default"))
            .active(config.general.remember_by_default)
            .build();
        g.add(&strip_row);
        g.add(&remember_row);
        general.add(&g);

        let g = group(tr!("Top Bar"), None);
        let tray_row = adw::SwitchRow::builder()
            .title(tr!("Show icon in the top bar"))
            .subtitle(if tray::host_available() {
                tr!("To open a typed or copied link, or the preferences. Also starts at login.")
            } else {
                tr!("GNOME needs the AppIndicator extension to show it.")
            })
            .active(tray::autostart_enabled())
            .build();
        g.add(&tray_row);
        general.add(&g);

        let g = group(
            tr!("Configuration File"),
            Some(tr!("Changes made here are saved immediately. Comments inside entries, instances and \
                 rules are not kept when saving from here.")),
        );
        let open_button = gtk::Button::builder().label(tr!("Open")).valign(gtk::Align::Center).build();
        let file_row = adw::ActionRow::builder()
            .title(contract_tilde(&path))
            .use_markup(false)
            .title_selectable(true)
            .build();
        file_row.add_suffix(&open_button);
        g.add(&file_row);
        general.add(&g);

        // --- Browsers --------------------------------------------------------
        let browsers_page = page("browsers", tr!("Browsers"), "web-browser-symbolic");
        let entries_group = group(
            tr!("Browsers and Profiles"),
            Some(tr!("Order and names in the selector. Hidden entries are not shown in the selector, \
                 but rules can still use them. Click a row to rename it.")),
        );
        let reset_button = gtk::Button::builder()
            .label(tr!("Reset"))
            .tooltip_text(tr!("Original order, names and visibility"))
            .valign(gtk::Align::Center)
            .css_classes(["flat"])
            .build();
        entries_group.set_header_suffix(Some(&reset_button));
        browsers_page.add(&entries_group);

        let instances_group = group(
            tr!("Custom Instances"),
            Some(tr!("A browser with its own data (sharing no session, cookies or extensions with the \
                 rest), or a profile with extra arguments.")),
        );
        let add_instance = add_button(tr!("Add instance"));
        instances_group.set_header_suffix(Some(&add_instance));
        let instances_placeholder = placeholder(tr!("No custom instances"));
        browsers_page.add(&instances_group);

        // --- Rules -----------------------------------------------------------
        let rules_page = page("rules", tr!("Rules"), "view-list-symbolic");
        let g = group(tr!("Test a URL"), Some(tr!("Check which rule would apply to a link.")));
        let test_row = adw::EntryRow::builder().title("URL").build();
        let test_result = adw::ActionRow::builder().use_markup(false).build();
        g.add(&test_row);
        g.add(&test_result);
        rules_page.add(&g);

        let rules_group = group(
            tr!("Rules"),
            Some(tr!("Evaluated from top to bottom; the first match wins. If none matches, the selector \
                 is shown.")),
        );
        let add_rule = add_button(tr!("Add rule"));
        rules_group.set_header_suffix(Some(&add_rule));
        let rules_placeholder =
            placeholder(tr!("No rules yet. Add one, or tick \"Remember this choice\" in the selector."));
        rules_page.add(&rules_group);

        // --- About -----------------------------------------------------------
        let (about_page, version_button) = about_page();

        dialog.add(&general);
        dialog.add(&browsers_page);
        dialog.add(&rules_page);
        dialog.add(&about_page);

        let prefs = Rc::new(Prefs {
            dialog,
            path,
            config: RefCell::new(config),
            load_error,
            catalog: RefCell::new(Catalog::default()),
            default_labels: RefCell::new(HashMap::new()),
            default_row,
            default_button,
            entries_group,
            entry_rows: RefCell::new(Vec::new()),
            instances_group,
            instance_rows: RefCell::new(Vec::new()),
            rules_group,
            rule_rows: RefCell::new(Vec::new()),
            rules_placeholder,
            instances_placeholder,
            test_row,
            test_result,
        });

        load_css();
        scroll_while_dragging(&prefs.entries_group);
        scroll_while_dragging(&prefs.rules_group);

        // Signals.
        let p = prefs.clone();
        prefs.default_button.connect_clicked(move |_| p.toggle_default());
        let p = prefs.clone();
        strip_row.connect_active_notify(move |r| {
            let v = r.is_active();
            p.update(|c| c.general.strip_tracking = v);
        });
        let p = prefs.clone();
        remember_row.connect_active_notify(move |r| {
            let v = r.is_active();
            p.update(|c| c.general.remember_by_default = v);
        });
        let p = prefs.clone();
        tray_row.connect_active_notify(move |r| p.set_tray(r.is_active()));
        let p = prefs.clone();
        open_button.connect_clicked(move |_| p.open_file());
        let p = prefs.clone();
        reset_button.connect_clicked(move |_| p.reset_entries());
        let p = prefs.clone();
        add_instance.connect_clicked(move |_| p.instance_dialog(None));
        let p = prefs.clone();
        add_rule.connect_clicked(move |_| p.rule_dialog(None));
        let p = prefs.clone();
        prefs.test_row.connect_changed(move |_| p.update_test());
        let p = prefs.clone();
        version_button.connect_clicked(move |b| {
            b.clipboard().set_text(VERSION);
            p.toast(tr!("Version copied to the clipboard"));
        });

        prefs.reload_catalog();
        prefs.refresh_default();
        prefs.refresh_entries(None);
        prefs.refresh_instances();
        prefs.refresh_rules(None);
        prefs
    }

    // --- State -------------------------------------------------------------

    /// Presents a sub-dialog over the preferences, or in its own window if
    /// the preferences aren't shown.
    fn present_child(&self, child: &impl IsA<adw::Dialog>) {
        if self.dialog.root().is_some() {
            child.present(Some(&self.dialog));
        } else {
            child.present(None::<&gtk::Widget>);
        }
    }

    /// Hooks for `scripts/screenshots.sh`: `GBS_SHOT_DIALOG` = `rule:N`,
    /// `instance:N`, `new-rule` or `new-instance` shows only that dialog.
    #[cfg(feature = "screenshots")]
    fn screenshot_dialog(self: &Rc<Self>) -> bool {
        let Ok(spec) = std::env::var("GBS_SHOT_DIALOG") else { return false };
        let index = |s: &str| s.split_once(':').and_then(|(_, n)| n.parse().ok());
        match spec.split(':').next() {
            Some("rule") => self.rule_dialog(index(&spec)),
            Some("new-rule") => self.rule_dialog(None),
            Some("instance") => self.instance_dialog(index(&spec)),
            Some("new-instance") => self.instance_dialog(None),
            _ => return false,
        }
        true
    }

    /// `GBS_SHOT_PAGE` selects a page; `GBS_SHOT_TEST_URL` fills "Test a URL".
    #[cfg(feature = "screenshots")]
    fn screenshot_page(&self) {
        if let Ok(page) = std::env::var("GBS_SHOT_PAGE") {
            self.dialog.set_visible_page_name(&page);
        }
        if let Ok(url) = std::env::var("GBS_SHOT_TEST_URL") {
            self.test_row.set_text(&url);
        }
    }

    fn toast(&self, msg: &str) {
        self.dialog.add_toast(adw::Toast::builder().title(glib::markup_escape_text(msg)).timeout(5).build());
    }

    fn toast_with_undo(self: &Rc<Self>, msg: &str, undo: impl Fn(&mut Config) + 'static) {
        let toast = adw::Toast::builder()
            .title(glib::markup_escape_text(msg))
            .button_label(tr!("Undo"))
            .timeout(8)
            .build();
        let p = self.clone();
        toast.connect_button_clicked(move |_| p.update(&undo));
        self.dialog.add_toast(toast);
    }

    fn reload_catalog(&self) {
        let config = self.config.borrow();
        let (catalog, _) = Catalog::load(&config);
        let pristine = Config { entries: vec![], ..config.clone() };
        let (defaults, _) = Catalog::load(&pristine);
        *self.default_labels.borrow_mut() = defaults.entries.into_iter().map(|e| (e.id, e.label)).collect();
        *self.catalog.borrow_mut() = catalog;
    }

    /// Applies a change, saves the file and refreshes the lists.
    fn update(self: &Rc<Self>, change: impl FnOnce(&mut Config)) {
        self.update_focus(change, None, None);
    }

    fn update_focus(
        self: &Rc<Self>,
        change: impl FnOnce(&mut Config),
        entry_focus: Option<(usize, Control)>,
        rule_focus: Option<(usize, Control)>,
    ) {
        if self.load_error.is_some() {
            self.toast(tr!("The configuration file has errors; fix it before editing"));
            return;
        }
        change(&mut self.config.borrow_mut());
        if let Err(e) = config::save_to(&self.path, &self.config.borrow()) {
            self.toast(&tr!("Could not save: {error}", error = format!("{e:#}")));
        }
        // Rebuild outside the signal handler that triggered the change.
        let p = self.clone();
        glib::idle_add_local_once(move || {
            p.reload_catalog();
            p.refresh_entries(entry_focus);
            p.refresh_instances();
            p.refresh_rules(rule_focus);
        });
    }

    // --- General -----------------------------------------------------------

    fn refresh_default(&self) {
        let button = &self.default_button;
        button.remove_css_class("suggested-action");
        if default_browser::is_default() {
            self.default_row.set_subtitle(tr!("This selector"));
            let prev = default_browser::previous_default();
            button.set_visible(prev.is_some());
            button.set_label(tr!("Restore the previous one"));
            button.set_tooltip_text(prev.map(|p| app_name(&p)).as_deref());
        } else {
            let current = default_browser::current_default().map(|id| app_name(&id));
            self.default_row.set_subtitle(current.as_deref().unwrap_or(tr!("None")));
            button.set_visible(true);
            button.set_label(tr!("Use the selector"));
            button.set_tooltip_text(None);
            button.add_css_class("suggested-action");
        }
    }

    fn toggle_default(&self) {
        let result = if default_browser::is_default() {
            default_browser::unset_default()
        } else {
            default_browser::set_default()
        };
        if let Err(e) = result {
            self.toast(&format!("{e:#}"));
        }
        self.refresh_default();
    }

    /// Shows or hides the top bar icon, now and at login. (A running icon
    /// quits by itself when it is disabled.)
    fn set_tray(&self, show: bool) {
        let result = tray::set_autostart(show).and_then(|()| if show { tray::start() } else { Ok(()) });
        if let Err(e) = result {
            self.toast(&format!("{e:#}"));
        }
    }

    fn open_file(&self) {
        if !self.path.exists() {
            let header = tr!(
                "# gnome-browser-selector configuration.\n# Commented example: {url}\n",
                url = tr!(
                    "https://github.com/valenciaj/gnome-browser-selector/blob/main/data/config.example.toml"
                )
            );
            let created = self
                .path
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&self.path, header));
            if let Err(e) = created {
                self.toast(&tr!("Could not create the file: {error}", error = e));
                return;
            }
        }
        let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(&self.path)));
        let parent = self.dialog.root().and_downcast::<gtk::Window>();
        launcher.launch(parent.as_ref(), gio::Cancellable::NONE, |res| {
            if let Err(e) = res {
                eprintln!(
                    "{}: {}",
                    tr!("error"),
                    tr!("could not open the configuration: {error}", error = e)
                );
            }
        });
    }

    // --- Entries -----------------------------------------------------------

    fn refresh_entries(self: &Rc<Self>, focus: Option<(usize, Control)>) {
        for r in self.entry_rows.borrow_mut().drain(..) {
            self.entries_group.remove(&r.row);
        }
        let catalog = self.catalog.borrow();
        let n = catalog.entries.len();
        let mut rows = Vec::with_capacity(n);
        for (i, e) in catalog.entries.iter().enumerate() {
            let mut subtitle = e.id.clone();
            if let Some(s) = &e.subtitle {
                subtitle = format!("{s} · {subtitle}");
            }
            let row = adw::ActionRow::builder()
                .title(&e.label)
                .subtitle(subtitle)
                .use_markup(false)
                .activatable(true)
                .build();
            row.add_prefix(&entry_icon(e));
            // Prefixes are prepended: the grip goes last to be leftmost.
            let grip = drag_grip();
            row.add_prefix(&grip);
            let switch = gtk::Switch::builder()
                .active(!e.hidden)
                .valign(gtk::Align::Center)
                .tooltip_text(tr!("Show in the selector"))
                .build();
            let (up, down) = move_buttons(i, n);
            row.add_suffix(&switch);
            row.add_suffix(&up);
            row.add_suffix(&down);

            let p = self.clone();
            row.connect_activated(move |_| p.rename_entry(i));
            let p = self.clone();
            switch.connect_active_notify(move |s| p.set_entry_hidden(i, !s.is_active()));
            let p = self.clone();
            up.connect_clicked(move |_| p.move_entry(i, false));
            let p = self.clone();
            down.connect_clicked(move |_| p.move_entry(i, true));
            let p = self.clone();
            make_reorderable(&row, &grip, RowDrag { list: RowList::Entries, index: i }, move |from, to| {
                p.reorder_entry(from, to)
            });

            self.entries_group.add(&row);
            rows.push(ListRow { row, switch: Some(switch), up, down });
        }
        if let Some((i, control)) = focus
            && let Some(r) = rows.get(i)
        {
            r.focus(control);
        }
        *self.entry_rows.borrow_mut() = rows;
    }

    /// Current entries as (id, label, hidden), in display order.
    fn entry_state(&self) -> Vec<(String, String, bool)> {
        self.catalog.borrow().entries.iter().map(|e| (e.id.clone(), e.label.clone(), e.hidden)).collect()
    }

    /// Stores the full order, labels and visibility as `[[entries]]`.
    fn write_entries(self: &Rc<Self>, state: Vec<(String, String, bool)>, focus: Option<(usize, Control)>) {
        let defaults = self.default_labels.borrow().clone();
        self.update_focus(
            move |c| {
                let ids: HashSet<String> = state.iter().map(|(id, _, _)| id.clone()).collect();
                // Keep overrides of entries that aren't detected right now
                // (e.g. a browser temporarily uninstalled).
                let unknown: Vec<EntryOverride> =
                    c.entries.iter().filter(|o| !ids.contains(&o.id)).cloned().collect();
                c.entries = state
                    .into_iter()
                    .map(|(id, label, hidden)| EntryOverride {
                        label: (defaults.get(&id) != Some(&label)).then_some(label),
                        hidden,
                        id,
                    })
                    .chain(unknown)
                    .collect();
            },
            focus,
            None,
        );
    }

    fn move_entry(self: &Rc<Self>, i: usize, down: bool) {
        let mut state = self.entry_state();
        let j = if down { i + 1 } else { i.wrapping_sub(1) };
        if j >= state.len() {
            return;
        }
        state.swap(i, j);
        self.write_entries(state, Some((j, if down { Control::Down } else { Control::Up })));
    }

    /// Moves an entry dragged from `from` so that it ends up at `to`.
    fn reorder_entry(self: &Rc<Self>, from: usize, to: usize) {
        let mut state = self.entry_state();
        if move_item(&mut state, from, to) {
            self.write_entries(state, Some((to, Control::Row)));
        }
    }

    fn set_entry_hidden(self: &Rc<Self>, i: usize, hidden: bool) {
        let mut state = self.entry_state();
        if state.get(i).is_none_or(|s| s.2 == hidden) {
            return;
        }
        state[i].2 = hidden;
        self.write_entries(state, Some((i, Control::Switch)));
    }

    fn rename_entry(self: &Rc<Self>, i: usize) {
        let state = self.entry_state();
        let Some((id, label, _)) = state.get(i).cloned() else { return };
        let default = self.default_labels.borrow().get(&id).cloned().unwrap_or_else(|| label.clone());

        let entry = gtk::Entry::builder().text(&label).activates_default(true).build();
        let alert = adw::AlertDialog::builder().heading(tr!("Rename")).body(&id).extra_child(&entry).build();
        alert.add_responses(&[
            ("cancel", tr!("_Cancel")),
            ("reset", tr!("_Original")),
            ("save", tr!("_Save")),
        ]);
        alert.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        alert.set_default_response(Some("save"));
        alert.set_close_response("cancel");
        let p = self.clone();
        alert.connect_response(None, move |_, response| {
            let new_label = match response {
                "save" => {
                    let t = entry.text().trim().to_string();
                    if t.is_empty() { default.clone() } else { t }
                }
                "reset" => default.clone(),
                _ => return,
            };
            let mut state = state.clone();
            state[i].1 = new_label;
            p.write_entries(state, Some((i, Control::Row)));
        });
        self.present_child(&alert);
    }

    fn reset_entries(self: &Rc<Self>) {
        let old = self.config.borrow().entries.clone();
        if old.is_empty() {
            return;
        }
        self.update(|c| c.entries.clear());
        self.toast_with_undo(tr!("Order and names reset"), move |c| c.entries = old.clone());
    }

    // --- Instances ---------------------------------------------------------

    fn refresh_instances(self: &Rc<Self>) {
        for r in self.instance_rows.borrow_mut().drain(..) {
            self.instances_group.remove(&r);
        }
        if self.instances_placeholder.parent().is_some() {
            self.instances_group.remove(&self.instances_placeholder);
        }
        let config = self.config.borrow();
        if config.instances.is_empty() {
            self.instances_group.add(&self.instances_placeholder);
        }
        let catalog = self.catalog.borrow();
        let mut rows = Vec::new();
        for (i, inst) in config.instances.iter().enumerate() {
            let browser = catalog.browsers.iter().find(|b| b.id == inst.browser);
            let mut parts = vec![match browser {
                Some(b) => b.name.clone(),
                None => tr!("⚠ browser \"{browser}\" not found", browser = inst.browser),
            }];
            if let Some(d) = &inst.data_dir {
                parts.push(tr!("data: {dir}", dir = d));
            }
            if let Some(p) = &inst.profile {
                parts.push(tr!("profile: {profile}", profile = p));
            }
            if !inst.args.is_empty() {
                parts.push(join_args(&inst.args));
            }
            parts.push(format!("id: {}", inst.id));
            let row = adw::ActionRow::builder()
                .title(&inst.label)
                .subtitle(parts.join(" · "))
                .use_markup(false)
                .activatable(true)
                .build();
            if let Some(e) = catalog.find(&inst.id) {
                row.add_prefix(&entry_icon(&e));
            }
            let delete = icon_button("user-trash-symbolic", tr!("Delete"));
            row.add_suffix(&delete);
            let p = self.clone();
            row.connect_activated(move |_| p.instance_dialog(Some(i)));
            let p = self.clone();
            delete.connect_clicked(move |_| p.delete_instance(i));
            self.instances_group.add(&row);
            rows.push(row);
        }
        *self.instance_rows.borrow_mut() = rows;
    }

    fn delete_instance(self: &Rc<Self>, i: usize) {
        let Some(inst) = self.config.borrow().instances.get(i).cloned() else { return };
        let used = self.config.borrow().rules.iter().filter(|r| r.entry == inst.id).count();
        self.update(|c| {
            c.instances.remove(i);
        });
        let mut msg = tr!("Instance \"{name}\" deleted", name = inst.label);
        if used > 0 {
            msg.push_str(&tr!(" (rules pointing to it: {n})", n = used));
        }
        self.toast_with_undo(&msg, move |c| {
            let at = i.min(c.instances.len());
            c.instances.insert(at, inst.clone());
        });
    }

    fn instance_dialog(self: &Rc<Self>, index: Option<usize>) {
        let existing = index.and_then(|i| self.config.borrow().instances.get(i).cloned());
        let catalog = self.catalog.borrow();

        let label_row = adw::EntryRow::builder().title(tr!("Name")).build();
        // Browsers (plus the configured one if it's missing).
        let mut browser_ids: Vec<String> = catalog.browsers.iter().map(|b| b.id.clone()).collect();
        let mut browser_names: Vec<String> = catalog.browsers.iter().map(|b| b.name.clone()).collect();
        if let Some(e) = &existing
            && !browser_ids.contains(&e.browser)
        {
            browser_ids.push(e.browser.clone());
            browser_names.push(tr!("⚠ {id} (not found)", id = e.browser));
        }
        let browser_row = combo_row(tr!("Browser"), &browser_names);
        let mode_row = combo_row(
            tr!("Type"),
            &[tr!("Isolated data"), tr!("Existing profile with arguments"), tr!("Browser with arguments")],
        );
        let dir_row = adw::EntryRow::builder().title(tr!("Data directory")).build();
        let pick = icon_button("folder-open-symbolic", "Elegir carpeta");
        dir_row.add_suffix(&pick);
        let profile_row =
            adw::EntryRow::builder().title(tr!("Profile (folder in Chromium, name in Firefox)")).build();
        let args_row = adw::EntryRow::builder().title(tr!("Extra arguments")).build();
        let id_row = adw::ActionRow::builder().title(tr!("Identifier")).use_markup(false).build();
        id_row.add_css_class("property");
        let error_row = adw::ActionRow::builder().use_markup(false).css_classes(["error"]).build();

        let used_ids: HashSet<String> = catalog
            .entries
            .iter()
            .map(|e| e.id.clone())
            .chain(catalog.browsers.iter().map(|b| b.id.clone()))
            .filter(|id| existing.as_ref().is_none_or(|e| &e.id != id))
            .collect();
        drop(catalog);

        match &existing {
            Some(e) => {
                label_row.set_text(&e.label);
                browser_row
                    .set_selected(browser_ids.iter().position(|b| *b == e.browser).unwrap_or(0) as u32);
                mode_row.set_selected(if e.data_dir.is_some() {
                    0
                } else if e.profile.is_some() {
                    1
                } else {
                    2
                });
                dir_row.set_text(e.data_dir.as_deref().unwrap_or(""));
                profile_row.set_text(e.profile.as_deref().unwrap_or(""));
                args_row.set_text(&join_args(&e.args));
            }
            None => mode_row.set_selected(0),
        }

        let g = group("", None);
        for w in [label_row.upcast_ref::<gtk::Widget>(), browser_row.upcast_ref(), mode_row.upcast_ref()] {
            g.add(w);
        }
        let g2 = group(
            "",
            Some(tr!("Empty data directories are created when the first link is opened. Arguments use \
                 shell syntax.")),
        );
        for w in [dir_row.upcast_ref::<gtk::Widget>(), profile_row.upcast_ref(), args_row.upcast_ref()] {
            g2.add(w);
        }
        let g3 = group("", None);
        g3.add(&id_row);
        g3.add(&error_row);
        let content = adw::PreferencesPage::new();
        content.add(&g);
        content.add(&g2);
        content.add(&g3);
        let title = if existing.is_some() { tr!("Edit Instance") } else { tr!("New Instance") };
        let (dialog, save) = form_dialog(title, &content);

        let existing_id = existing.as_ref().map(|e| e.id.clone());
        let browsers = Rc::new(browser_ids);
        // Builds the instance from the form, or explains what's wrong.
        let build = {
            let (label_row, browser_row, mode_row, dir_row, profile_row, args_row) = (
                label_row.clone(),
                browser_row.clone(),
                mode_row.clone(),
                dir_row.clone(),
                profile_row.clone(),
                args_row.clone(),
            );
            let browsers = browsers.clone();
            let p = self.clone();
            move || -> Result<InstanceConfig, String> {
                let label = label_row.text().trim().to_string();
                if label.is_empty() {
                    return Err(tr!("Enter a name").into());
                }
                let id = existing_id.clone().unwrap_or_else(|| unique_id(&slug(&label), &used_ids));
                let browser = browsers.get(browser_row.selected() as usize).cloned().unwrap_or_default();
                let family = p.catalog.borrow().browsers.iter().find(|b| b.id == browser).map(|b| b.family);
                let args = parse_args(&args_row.text())?;
                let (mut data_dir, mut profile) = (None, None);
                match mode_row.selected() {
                    0 => {
                        let d = dir_row.text().trim().to_string();
                        data_dir = Some(if d.is_empty() {
                            format!("~/.local/share/{}/instances/{id}", config::APP_DIR)
                        } else {
                            d
                        });
                    }
                    1 => {
                        let pr = profile_row.text().trim().to_string();
                        if pr.is_empty() {
                            return Err(tr!("Enter the profile").into());
                        }
                        profile = Some(pr);
                    }
                    _ => {}
                }
                if family == Some(Family::Other) && (data_dir.is_some() || profile.is_some()) {
                    return Err(tr!(
                        "This browser supports neither profiles nor isolated data; use \"Browser with \
                         arguments\""
                    )
                    .into());
                }
                Ok(InstanceConfig { id, label, browser, data_dir, profile, args })
            }
        };
        let build = Rc::new(build);

        let validate = {
            let (build, save, id_row, error_row, mode_row, dir_row, profile_row) = (
                build.clone(),
                save.clone(),
                id_row.clone(),
                error_row.clone(),
                mode_row.clone(),
                dir_row.clone(),
                profile_row.clone(),
            );
            move || {
                dir_row.set_visible(mode_row.selected() == 0);
                profile_row.set_visible(mode_row.selected() == 1);
                match build() {
                    Ok(inst) => {
                        id_row.set_subtitle(&inst.id);
                        error_row.set_visible(false);
                        save.set_sensitive(true);
                    }
                    Err(e) => {
                        error_row.set_title(&e);
                        error_row.set_visible(true);
                        save.set_sensitive(false);
                    }
                }
            }
        };
        let validate = Rc::new(validate);
        for row in [&label_row, &dir_row, &profile_row, &args_row] {
            let v = validate.clone();
            row.connect_changed(move |_| v());
        }
        for row in [&browser_row, &mode_row] {
            let v = validate.clone();
            row.connect_selected_notify(move |_| v());
        }
        validate();

        let parent = self.dialog.clone();
        let dr = dir_row.clone();
        pick.connect_clicked(move |_| {
            let window = parent.root().and_downcast::<gtk::Window>();
            let chooser = gtk::FileDialog::builder().title(tr!("Data directory")).modal(true).build();
            let dr = dr.clone();
            chooser.select_folder(window.as_ref(), gio::Cancellable::NONE, move |res| {
                if let Ok(path) = res.map(|f| f.path()) {
                    dr.set_text(&path.map(|p| contract_tilde(&p)).unwrap_or_default());
                }
            });
        });

        let p = self.clone();
        let d = dialog.clone();
        save.connect_clicked(move |_| {
            let Ok(inst) = build() else { return };
            p.update(|c| match index {
                Some(i) if i < c.instances.len() => c.instances[i] = inst,
                _ => c.instances.push(inst),
            });
            d.close();
        });
        self.present_child(&dialog);
    }

    // --- Rules -------------------------------------------------------------

    /// "Label — Browser" for an entry id, if it exists.
    fn entry_name(&self, id: &str) -> Option<String> {
        self.catalog.borrow().find(id).map(|e| entry_name(&e))
    }

    fn describe_rule(&self, rule: &RuleConfig) -> String {
        let mut parts = Vec::new();
        let kind = match rule.kind {
            RuleKind::Domain => tr!("Domain"),
            RuleKind::Prefix => tr!("Prefix"),
            RuleKind::Regex => tr!("Regular expression"),
        };
        let what = if rule.name.is_some() {
            tr!("{kind} \"{pattern}\"", kind = kind, pattern = rule.pattern)
        } else {
            kind.to_string()
        };
        parts.push(match self.entry_name(&rule.entry) {
            Some(n) => format!("{what} → {n}"),
            None => format!("{what} → {}", tr!("⚠ \"{id}\" not found", id = rule.entry)),
        });
        if rule.private {
            parts.push(tr!("private").into());
        }
        match rule.open_in {
            OpenIn::Default => {}
            OpenIn::Tab => parts.push(tr!("new tab").into()),
            OpenIn::Window => parts.push(tr!("new window").into()),
        }
        parts.join(" · ")
    }

    fn refresh_rules(self: &Rc<Self>, focus: Option<(usize, Control)>) {
        for r in self.rule_rows.borrow_mut().drain(..) {
            self.rules_group.remove(&r.row);
        }
        if self.rules_placeholder.parent().is_some() {
            self.rules_group.remove(&self.rules_placeholder);
        }
        let config = self.config.borrow();
        if config.rules.is_empty() {
            self.rules_group.add(&self.rules_placeholder);
        }
        let n = config.rules.len();
        let mut rows = Vec::with_capacity(n);
        for (i, rule) in config.rules.iter().enumerate() {
            let title = rule.name.clone().unwrap_or_else(|| rule.pattern.clone());
            let row = adw::ActionRow::builder()
                .title(format!("{}. {title}", i + 1))
                .subtitle(self.describe_rule(rule))
                .use_markup(false)
                .activatable(true)
                .build();
            let problem = match Rule::compile(i + 1, rule.clone()) {
                Err(e) => Some(e),
                Ok(_) if self.entry_name(&rule.entry).is_none() => {
                    Some(tr!("The target entry does not exist; the rule is ignored").to_string())
                }
                Ok(_) => None,
            };
            if let Some(problem) = problem {
                let icon = gtk::Image::builder()
                    .icon_name("dialog-warning-symbolic")
                    .tooltip_text(problem)
                    .css_classes(["warning"])
                    .build();
                row.add_prefix(&icon);
            }
            // Prefixes are prepended: the grip goes last to be leftmost.
            let grip = drag_grip();
            row.add_prefix(&grip);
            if !rule.enabled {
                row.add_css_class("dim-label");
            }
            let switch = gtk::Switch::builder()
                .active(rule.enabled)
                .valign(gtk::Align::Center)
                .tooltip_text(tr!("Enabled"))
                .build();
            let (up, down) = move_buttons(i, n);
            let delete = icon_button("user-trash-symbolic", tr!("Delete"));
            row.add_suffix(&switch);
            row.add_suffix(&up);
            row.add_suffix(&down);
            row.add_suffix(&delete);

            let p = self.clone();
            row.connect_activated(move |_| p.rule_dialog(Some(i)));
            let p = self.clone();
            switch.connect_active_notify(move |s| {
                let enabled = s.is_active();
                p.update_focus(
                    |c| {
                        if let Some(r) = c.rules.get_mut(i) {
                            r.enabled = enabled;
                        }
                    },
                    None,
                    Some((i, Control::Switch)),
                );
            });
            let p = self.clone();
            up.connect_clicked(move |_| p.move_rule(i, false));
            let p = self.clone();
            down.connect_clicked(move |_| p.move_rule(i, true));
            let p = self.clone();
            delete.connect_clicked(move |_| p.delete_rule(i));
            let p = self.clone();
            make_reorderable(&row, &grip, RowDrag { list: RowList::Rules, index: i }, move |from, to| {
                p.reorder_rule(from, to)
            });

            self.rules_group.add(&row);
            rows.push(ListRow { row, switch: Some(switch), up, down });
        }
        drop(config);
        if let Some((i, control)) = focus
            && let Some(r) = rows.get(i)
        {
            r.focus(control);
        }
        *self.rule_rows.borrow_mut() = rows;
        self.update_test();
    }

    fn move_rule(self: &Rc<Self>, i: usize, down: bool) {
        let j = if down { i + 1 } else { i.wrapping_sub(1) };
        if j >= self.config.borrow().rules.len() {
            return;
        }
        self.update_focus(
            |c| c.rules.swap(i, j),
            None,
            Some((j, if down { Control::Down } else { Control::Up })),
        );
    }

    /// Moves a rule dragged from `from` so that it ends up at `to`.
    fn reorder_rule(self: &Rc<Self>, from: usize, to: usize) {
        let len = self.config.borrow().rules.len();
        if from == to || from >= len || to >= len {
            return;
        }
        self.update_focus(
            |c| {
                move_item(&mut c.rules, from, to);
            },
            None,
            Some((to, Control::Row)),
        );
    }

    fn delete_rule(self: &Rc<Self>, i: usize) {
        let Some(rule) = self.config.borrow().rules.get(i).cloned() else { return };
        self.update(|c| {
            c.rules.remove(i);
        });
        self.toast_with_undo(&tr!("Rule \"{pattern}\" deleted", pattern = rule.pattern), move |c| {
            let at = i.min(c.rules.len());
            c.rules.insert(at, rule.clone());
        });
    }

    /// Shows which rule would apply to the URL in the test field.
    fn update_test(&self) {
        let text = self.test_row.text();
        let r = &self.test_result;
        r.remove_css_class("error");
        if text.trim().is_empty() {
            r.set_title(tr!("Type a URL to see which rule would apply"));
            r.set_subtitle("");
            return;
        }
        let url = match urlutil::normalize_arg(&text) {
            Ok(u) => u,
            Err(e) => {
                r.set_title(tr!("Invalid URL"));
                r.set_subtitle(&e.to_string());
                r.add_css_class("error");
                return;
            }
        };
        let config = self.config.borrow();
        let url = if config.general.strip_tracking { urlutil::strip_tracking(&url) } else { url };
        let (compiled, _) = rules::compile_all(&config.rules);
        let catalog = self.catalog.borrow();
        let hit = compiled
            .iter()
            .filter(|rule| rule.matches(&url))
            .find_map(|rule| catalog.find(&rule.config.entry).map(|e| (rule, e)));
        match hit {
            Some((rule, entry)) => {
                r.set_title(&tr!("Rule {n}: \"{pattern}\"", n = rule.index, pattern = rule.config.pattern));
                let mut s = tr!("Will open with {entry}", entry = entry_name(&entry));
                if rule.config.private {
                    s.push_str(tr!(", in private mode"));
                }
                match rule.config.open_in {
                    OpenIn::Window => s.push_str(tr!(", in a new window")),
                    OpenIn::Tab => s.push_str(tr!(", in a new tab")),
                    OpenIn::Default => {}
                }
                r.set_subtitle(&s);
            }
            None => {
                r.set_title(tr!("No rule matches"));
                r.set_subtitle(tr!("The selector will be shown"));
            }
        }
    }

    fn rule_dialog(self: &Rc<Self>, index: Option<usize>) {
        let existing = index.and_then(|i| self.config.borrow().rules.get(i).cloned());
        let catalog = self.catalog.borrow();
        let mut ids: Vec<String> = catalog.entries.iter().map(|e| e.id.clone()).collect();
        let mut names: Vec<String> = catalog
            .entries
            .iter()
            .map(|e| if e.hidden { tr!("{entry} (hidden)", entry = entry_name(e)) } else { entry_name(e) })
            .collect();
        drop(catalog);
        let rule = existing.clone().unwrap_or(RuleConfig {
            name: None,
            kind: RuleKind::Domain,
            pattern: String::new(),
            entry: ids.first().cloned().unwrap_or_default(),
            private: false,
            open_in: OpenIn::Default,
            enabled: true,
        });
        if !ids.contains(&rule.entry) {
            ids.push(rule.entry.clone());
            names.push(tr!("⚠ {id} (not found)", id = rule.entry));
        }

        let kind_row = combo_row(tr!("Type"), &[tr!("Domain"), tr!("URL prefix"), tr!("Regular expression")]);
        kind_row.set_selected(match rule.kind {
            RuleKind::Domain => 0,
            RuleKind::Prefix => 1,
            RuleKind::Regex => 2,
        });
        let pattern_row = adw::EntryRow::builder().title(tr!("Pattern")).text(&rule.pattern).build();
        let entry_row = combo_row(tr!("Open with"), &names);
        entry_row.set_enable_search(true);
        entry_row.set_selected(ids.iter().position(|i| *i == rule.entry).unwrap_or(0) as u32);
        let private_row =
            adw::SwitchRow::builder().title(tr!("Private / incognito mode")).active(rule.private).build();
        let open_row =
            combo_row(tr!("Open in"), &[tr!("Browser default"), tr!("New tab"), tr!("New window")]);
        open_row.set_selected(match rule.open_in {
            OpenIn::Default => 0,
            OpenIn::Tab => 1,
            OpenIn::Window => 2,
        });
        let name_row = adw::EntryRow::builder()
            .title(tr!("Description (optional)"))
            .text(rule.name.as_deref().unwrap_or(""))
            .build();
        let enabled_row = adw::SwitchRow::builder().title(tr!("Enabled")).active(rule.enabled).build();

        let pattern_group = group("", None);
        pattern_group.add(&kind_row);
        pattern_group.add(&pattern_row);
        let target_group = group("", None);
        for w in [
            entry_row.upcast_ref::<gtk::Widget>(),
            private_row.upcast_ref(),
            open_row.upcast_ref(),
            name_row.upcast_ref(),
            enabled_row.upcast_ref(),
        ] {
            target_group.add(w);
        }
        let test_group = group(tr!("Test"), None);
        let test_row = adw::EntryRow::builder().title(tr!("Test URL")).build();
        let test_result = adw::ActionRow::builder().use_markup(false).build();
        test_group.add(&test_row);
        test_group.add(&test_result);

        let content = adw::PreferencesPage::new();
        content.add(&pattern_group);
        content.add(&target_group);
        content.add(&test_group);
        let title = if existing.is_some() { tr!("Edit Rule") } else { tr!("New Rule") };
        let (dialog, save) = form_dialog(title, &content);

        let build = {
            let (kind_row, pattern_row, entry_row, private_row, open_row, name_row, enabled_row) = (
                kind_row.clone(),
                pattern_row.clone(),
                entry_row.clone(),
                private_row.clone(),
                open_row.clone(),
                name_row.clone(),
                enabled_row.clone(),
            );
            move || RuleConfig {
                name: Some(name_row.text().trim().to_string()).filter(|s| !s.is_empty()),
                kind: match kind_row.selected() {
                    1 => RuleKind::Prefix,
                    2 => RuleKind::Regex,
                    _ => RuleKind::Domain,
                },
                pattern: pattern_row.text().trim().to_string(),
                entry: ids.get(entry_row.selected() as usize).cloned().unwrap_or_default(),
                private: private_row.is_active(),
                open_in: match open_row.selected() {
                    1 => OpenIn::Tab,
                    2 => OpenIn::Window,
                    _ => OpenIn::Default,
                },
                enabled: enabled_row.is_active(),
            }
        };
        let build = Rc::new(build);

        let validate = {
            let (build, save, pattern_row, pattern_group, test_row, test_result) = (
                build.clone(),
                save.clone(),
                pattern_row.clone(),
                pattern_group.clone(),
                test_row.clone(),
                test_result.clone(),
            );
            move || {
                let mut rule = build();
                pattern_group.set_description(Some(match rule.kind {
                    RuleKind::Domain => {
                        tr!("Compared with the link's domain. \"valenciaj.example\": only that domain. \
                         \"*.valenciaj.example\": the domain and its subdomains. \"dev-*.foo.com\": \
                         \"*\" inside one part of the name, never crossing dots.")
                    }
                    RuleKind::Prefix => tr!(
                        "Start of the URL, case-insensitive; without \"https://\" it applies to http and \
                         https. \"github.com/valenciaj\": that user and everything below, but not \
                         \"github.com/valenciaj-labs\". End with \"*\" for a literal prefix."
                    ),
                    RuleKind::Regex => {
                        tr!("Regular expression over the whole URL, case-insensitive. Example: \
                         ^https://github\\.com/valenciaj-labs/")
                    }
                }));
                pattern_row.remove_css_class("error");
                pattern_row.set_tooltip_text(None);
                test_result.set_visible(false);
                if rule.pattern.is_empty() {
                    save.set_sensitive(false);
                    return;
                }
                rule.enabled = true;
                match Rule::compile(1, rule) {
                    Err(e) => {
                        pattern_row.add_css_class("error");
                        pattern_row.set_tooltip_text(Some(&e));
                        save.set_sensitive(false);
                    }
                    Ok(compiled) => {
                        save.set_sensitive(true);
                        let text = test_row.text();
                        if let Ok(url) = urlutil::normalize_arg(&text) {
                            test_result.set_visible(true);
                            if compiled.matches(&url) {
                                test_result.set_title(tr!("✔ Matches"));
                            } else {
                                test_result.set_title(tr!("✘ Does not match"));
                            }
                        }
                    }
                }
            }
        };
        let validate = Rc::new(validate);
        for row in [&pattern_row, &test_row] {
            let v = validate.clone();
            row.connect_changed(move |_| v());
        }
        let v = validate.clone();
        kind_row.connect_selected_notify(move |_| v());
        validate();

        let p = self.clone();
        let d = dialog.clone();
        save.connect_clicked(move |_| {
            let rule = build();
            let focus = index.unwrap_or(usize::MAX);
            p.update_focus(
                |c| match index {
                    Some(i) if i < c.rules.len() => c.rules[i] = rule,
                    _ => c.rules.push(rule),
                },
                None,
                (focus != usize::MAX).then_some((focus, Control::Row)),
            );
            d.close();
        });
        self.present_child(&dialog);
    }
}

// --- Helpers -----------------------------------------------------------------

fn page(name: &str, title: &str, icon: &str) -> adw::PreferencesPage {
    adw::PreferencesPage::builder().name(name).title(title).icon_name(icon).build()
}

fn group(title: &str, description: Option<&str>) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder().title(title).build();
    g.set_description(description);
    g
}

fn placeholder(text: &str) -> adw::ActionRow {
    adw::ActionRow::builder().title(text).use_markup(false).css_classes(["dim-label"]).build()
}

fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    gtk::Button::builder()
        .icon_name(icon)
        .tooltip_text(tooltip)
        .valign(gtk::Align::Center)
        .css_classes(["flat", "circular"])
        .build()
}

fn add_button(tooltip: &str) -> gtk::Button {
    let b = gtk::Button::builder()
        .child(&adw::ButtonContent::builder().icon_name("list-add-symbolic").label(tr!("Add")).build())
        .tooltip_text(tooltip)
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    b.update_property(&[gtk::accessible::Property::Label(tooltip)]);
    b
}

fn move_buttons(i: usize, n: usize) -> (gtk::Button, gtk::Button) {
    let up = icon_button("go-up-symbolic", tr!("Move up"));
    let down = icon_button("go-down-symbolic", tr!("Move down"));
    up.set_sensitive(i > 0);
    down.set_sensitive(i + 1 < n);
    (up, down)
}

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The About page: what the application is, its links and versions.
/// Returns the page and the version button (it copies the version).
fn about_page() -> (adw::PreferencesPage, gtk::Button) {
    let about = page("about", tr!("About"), "help-about-symbolic");

    // Header, like GNOME's About dialogs.
    let header = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .halign(gtk::Align::Center)
        .margin_top(6)
        .build();
    let icon = gtk::Image::builder()
        .icon_name(APP_ID)
        .pixel_size(128)
        .css_classes(["icon-dropshadow"])
        .margin_bottom(6)
        .build();
    let name = gtk::Label::builder().label(tr!("Browser Selector")).css_classes(["title-1"]).build();
    let developer = gtk::Label::new(Some(env!("CARGO_PKG_AUTHORS")));
    let version = gtk::Button::builder()
        .label(VERSION)
        .tooltip_text(tr!("Copy the version"))
        .halign(gtk::Align::Center)
        .margin_top(6)
        .css_classes(["flat", "about-version"])
        .build();
    let description = gtk::Label::builder()
        .label(crate::i18n::tr(env!("CARGO_PKG_DESCRIPTION")))
        .wrap(true)
        .justify(gtk::Justification::Center)
        .css_classes(["dim-label"])
        .margin_top(6)
        .build();
    header.append(&icon);
    header.append(&name);
    header.append(&developer);
    header.append(&version);
    header.append(&description);
    let g = adw::PreferencesGroup::new();
    g.add(&header);
    about.add(&g);

    let repo = env!("CARGO_PKG_REPOSITORY");
    let g = adw::PreferencesGroup::new();
    for (title, url) in [
        (tr!("Website"), repo.to_string()),
        (tr!("Report an Issue"), format!("{repo}/issues")),
        (
            tr!("Release Notes"),
            tr!("https://github.com/valenciaj/gnome-browser-selector/blob/main/CHANGELOG.md").into(),
        ),
        (
            tr!("User Manual"),
            tr!("https://github.com/valenciaj/gnome-browser-selector/blob/main/docs/manual/manual.en.md")
                .into(),
        ),
    ] {
        g.add(&link_row(title, &url));
    }
    about.add(&g);

    let g = group(tr!("Details"), None);
    let info = |title: &str, value: &str| {
        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(value)
            .subtitle_selectable(true)
            .use_markup(false)
            .css_classes(["property"])
            .build();
        g.add(&row);
    };
    info(tr!("Application ID"), APP_ID);
    info(
        tr!("Libraries"),
        &format!(
            "GTK {}.{}.{} · libadwaita {}.{}.{}",
            gtk::major_version(),
            gtk::minor_version(),
            gtk::micro_version(),
            adw::major_version(),
            adw::minor_version(),
            adw::micro_version()
        ),
    );
    let license = link_row(tr!("License"), &format!("{repo}/blob/main/LICENSE"));
    license.set_subtitle(&tr!("MIT License · © 2026 {author}", author = env!("CARGO_PKG_AUTHORS")));
    g.add(&license);
    about.add(&g);

    (about, version)
}

/// A row that opens `url` in the browser.
fn link_row(title: &str, url: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(title).tooltip_text(url).activatable(true).build();
    row.add_suffix(&gtk::Image::from_icon_name("adw-external-link-symbolic"));
    let url = url.to_string();
    row.connect_activated(move |row| {
        let parent = row.root().and_downcast::<gtk::Window>();
        gtk::UriLauncher::new(&url).launch(parent.as_ref(), gio::Cancellable::NONE, |res| {
            if let Err(e) = res {
                eprintln!("{}: {e}", tr!("error"));
            }
        });
    });
    row
}

/// Grip shown at the start of a row that can be dragged to reorder it.
fn drag_grip() -> gtk::Image {
    gtk::Image::builder()
        .icon_name("list-drag-handle-symbolic")
        .tooltip_text(tr!("Drag to reorder"))
        .css_classes(["dim-label", "drag-grip"])
        .cursor(&gdk::Cursor::from_name("grab", None).expect("cursor without fallback"))
        .build()
}

/// Lets `row` be dragged by its `grip` and dropped over another row of the
/// same list: above or below it depending on the pointer. `on_move(from,
/// to)` gets the original and the final position.
fn make_reorderable(
    row: &adw::ActionRow,
    grip: &gtk::Image,
    drag: RowDrag,
    on_move: impl Fn(usize, usize) + 'static,
) {
    // The handlers find the row through their controller: holding it in the
    // closures would keep every rebuilt row alive.
    fn grip_row(source: &gtk::DragSource) -> Option<adw::ActionRow> {
        source.widget()?.ancestor(adw::ActionRow::static_type()).and_downcast()
    }
    fn target_row(target: &gtk::DropTarget) -> Option<adw::ActionRow> {
        target.widget().and_downcast()
    }

    // --- Source: the grip --------------------------------------------------
    let source = gtk::DragSource::builder().actions(gdk::DragAction::MOVE).build();
    // Pointer position inside the row when the drag starts.
    let hotspot = Rc::new(Cell::new((0, 0)));
    let h = hotspot.clone();
    source.connect_prepare(move |source, x, y| {
        let point = graphene::Point::new(x as f32, y as f32);
        let point = source
            .widget()
            .zip(grip_row(source))
            .and_then(|(grip, row)| grip.compute_point(&row, &point))
            .unwrap_or(point);
        h.set((point.x() as i32, point.y() as i32));
        Some(gdk::ContentProvider::for_value(&drag.to_value()))
    });
    source.connect_drag_begin(move |source, gdk_drag| {
        let Some(row) = grip_row(source) else { return };
        // The icon is a snapshot of the row inside a card, like the list.
        let (width, height) = (row.width(), row.height());
        let picture = gtk::Picture::for_paintable(&gtk::WidgetPaintable::new(Some(&row)).current_image());
        picture.set_size_request(width, height);
        let card = gtk::ListBox::builder().css_classes(["boxed-list"]).build();
        card.append(&picture);
        card.set_size_request(width, height);
        gtk::DragIcon::for_drag(gdk_drag).set_child(Some(&card));
        let (x, y) = hotspot.get();
        gdk_drag.set_hotspot(x, y);
        row.add_css_class("dragging");
    });
    source.connect_drag_end(|source, _, _| {
        if let Some(row) = grip_row(source) {
            row.remove_css_class("dragging");
        }
    });
    grip.add_controller(source);

    // --- Target: the whole row ---------------------------------------------
    let target = gtk::DropTarget::new(RowDrag::static_type(), gdk::DragAction::MOVE);
    // Know what is dragged while hovering, to only highlight valid drops.
    target.set_preload(true);
    let RowDrag { list, index } = drag;
    // Final position of the dragged row, or None if the drop changes nothing.
    let destination = move |value: Option<&glib::Value>, row: &adw::ActionRow, y: f64| {
        let dragged = value?.get::<RowDrag>().ok().filter(|d| d.list == list)?;
        let below = y > f64::from(row.height()) / 2.0;
        let to = drop_index(dragged.index, index, below);
        (to != dragged.index).then_some((dragged.index, to, below))
    };
    let clear = |row: &adw::ActionRow| {
        row.remove_css_class("drop-above");
        row.remove_css_class("drop-below");
    };
    target.connect_motion(move |target, _, y| {
        let Some(row) = target_row(target) else { return gdk::DragAction::empty() };
        clear(&row);
        match destination(target.value().as_ref(), &row, y) {
            Some((_, _, below)) => {
                row.add_css_class(if below { "drop-below" } else { "drop-above" });
                gdk::DragAction::MOVE
            }
            None => gdk::DragAction::empty(),
        }
    });
    target.connect_leave(move |target| {
        if let Some(row) = target_row(target) {
            clear(&row);
        }
    });
    target.connect_drop(move |target, value, _, y| {
        let Some(row) = target_row(target) else { return false };
        clear(&row);
        match destination(Some(value), &row, y) {
            Some((from, to, _)) => {
                on_move(from, to);
                true
            }
            None => false,
        }
    });
    row.add_controller(target);
}

/// Scrolls the page of `group` while something is dragged near its top or
/// bottom edge: the mouse wheel does nothing in the middle of a drag, so
/// this is the only way to reach rows that are out of sight.
fn scroll_while_dragging(group: &adw::PreferencesGroup) {
    /// Height of the band, at each edge, that scrolls; and the top speed.
    const EDGE: f64 = 64.0;
    const MAX_STEP: f64 = 12.0;
    let Some(scrolled) =
        group.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>()
    else {
        return;
    };
    let motion = gtk::DropControllerMotion::new();
    // Pixels per frame: negative scrolls up.
    let step = Rc::new(Cell::new(0.0));
    let ticking = Rc::new(Cell::new(false));
    let update = {
        let (step, ticking) = (step.clone(), ticking.clone());
        move |motion: &gtk::DropControllerMotion, y: f64| {
            let Some(sw) = motion.widget().and_downcast::<gtk::ScrolledWindow>() else { return };
            let height = f64::from(sw.height());
            step.set(if y < EDGE {
                -MAX_STEP * (EDGE - y) / EDGE
            } else if y > height - EDGE {
                MAX_STEP * (y - (height - EDGE)) / EDGE
            } else {
                0.0
            });
            if step.get() == 0.0 || ticking.replace(true) {
                return;
            }
            let (step, ticking, motion) = (step.clone(), ticking.clone(), motion.clone());
            sw.add_tick_callback(move |sw, _| {
                if step.get() == 0.0 || !motion.contains_pointer() {
                    ticking.set(false);
                    return glib::ControlFlow::Break;
                }
                let adj = sw.vadjustment();
                adj.set_value((adj.value() + step.get()).clamp(adj.lower(), adj.upper() - adj.page_size()));
                glib::ControlFlow::Continue
            });
        }
    };
    let on_enter = update.clone();
    motion.connect_enter(move |m, _, y| on_enter(m, y));
    motion.connect_motion(move |m, _, y| update(m, y));
    motion.connect_leave(move |_| step.set(0.0));
    scrolled.add_controller(motion);
}

/// Final position of a row dragged from `from` and dropped above (or
/// `below`) the row at `over`, once it has been taken out of the list.
fn drop_index(from: usize, over: usize, below: bool) -> usize {
    let insert_at = over + usize::from(below);
    if insert_at > from { insert_at - 1 } else { insert_at }
}

/// Moves the item at `from` to position `to`, shifting the ones between.
/// Returns false (and changes nothing) if there is nothing to move.
fn move_item<T>(items: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from == to || from >= items.len() || to >= items.len() {
        return false;
    }
    let item = items.remove(from);
    items.insert(to, item);
    true
}

/// Styles of the preferences: where a dragged row will land, the row that
/// is being moved and the About page. Loaded once.
fn load_css() {
    thread_local!(static LOADED: Cell<bool> = const { Cell::new(false) });
    if LOADED.replace(true) {
        return;
    }
    let Some(display) = gdk::Display::default() else { return };
    let provider = gtk::CssProvider::new();
    provider.load_from_string(
        "row.drop-above { box-shadow: inset 0 2px 0 0 var(--accent-bg-color); }\n\
         row.drop-below { box-shadow: inset 0 -2px 0 0 var(--accent-bg-color); }\n\
         row.dragging { opacity: 0.4; }\n\
         .drag-grip { padding: 6px 2px; }\n\
         .about-version { padding: 3px 18px; border-radius: 999px; min-height: 0; \
                          color: var(--accent-color); \
                          background: color-mix(in srgb, var(--accent-bg-color) 12%, transparent); }\n",
    );
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

fn combo_row(title: &str, items: &[impl AsRef<str>]) -> adw::ComboRow {
    let items: Vec<&str> = items.iter().map(AsRef::as_ref).collect();
    adw::ComboRow::builder().title(title).model(&gtk::StringList::new(&items)).build()
}

/// A dialog with Cancel/Save buttons around `content`.
fn form_dialog(title: &str, content: &adw::PreferencesPage) -> (adw::Dialog, gtk::Button) {
    let cancel = gtk::Button::with_mnemonic(tr!("_Cancel"));
    let save = gtk::Button::builder()
        .label(tr!("_Save"))
        .use_underline(true)
        .css_classes(["suggested-action"])
        .build();
    let header =
        adw::HeaderBar::builder().show_start_title_buttons(false).show_end_title_buttons(false).build();
    header.pack_start(&cancel);
    header.pack_end(&save);
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(content));
    let dialog = adw::Dialog::builder()
        .title(title)
        .content_width(520)
        .content_height(640)
        .child(&toolbar)
        .default_widget(&save)
        .build();
    let d = dialog.clone();
    cancel.connect_clicked(move |_| {
        d.close();
    });
    (dialog, save)
}

fn entry_icon(e: &Entry) -> gtk::Image {
    let icon = e
        .browser
        .icon
        .as_deref()
        .and_then(|s| gio::Icon::for_string(s).ok())
        .unwrap_or_else(|| gio::ThemedIcon::new("web-browser").upcast());
    let image = gtk::Image::from_gicon(&icon);
    image.set_pixel_size(32);
    image
}

fn entry_name(e: &Entry) -> String {
    let mut s = match &e.subtitle {
        Some(sub) => format!("{} — {sub}", e.label),
        None => e.label.clone(),
    };
    if matches!(e.target, Target::Isolated(_)) {
        s.push_str(&format!(" ({})", tr!("isolated")));
    }
    s
}

fn app_name(desktop_id: &str) -> String {
    gio_unix::DesktopAppInfo::new(desktop_id)
        .map(|a| a.display_name().to_string())
        .unwrap_or_else(|| desktop_id.to_string())
}

fn join_args(args: &[String]) -> String {
    args.iter().map(|a| glib::shell_quote(a).to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ")
}

fn parse_args(text: &str) -> Result<Vec<String>, String> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    glib::shell_parse_argv(text)
        .map(|v| v.into_iter().map(|s| s.to_string_lossy().into_owned()).collect())
        .map_err(|e| tr!("Invalid arguments: {error}", error = e))
}

fn contract_tilde(path: &Path) -> String {
    match path.strip_prefix(glib::home_dir()) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// Lower-case ASCII identifier from a label ("Chrome (pruebas)" → "chrome-pruebas").
pub fn slug(label: &str) -> String {
    let mut out = String::new();
    for c in label.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "instance".into() } else { out }
}

fn unique_id(base: &str, used: &HashSet<String>) -> String {
    if !used.contains(base) {
        return base.to_string();
    }
    (2..).map(|n| format!("{base}-{n}")).find(|id| !used.contains(id)).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(slug("Chrome (pruebas)"), "chrome-pruebas");
        assert_eq!(slug("  Señor Niño — Firefox!! "), "senor-nino-firefox");
        assert_eq!(slug("???"), "instance");
    }

    #[test]
    fn unique_ids() {
        let used: HashSet<String> = ["a", "a-2"].into_iter().map(String::from).collect();
        assert_eq!(unique_id("a", &used), "a-3");
        assert_eq!(unique_id("b", &used), "b");
    }

    #[test]
    fn args_roundtrip() {
        let args = vec!["--x=1".to_string(), "con espacio".to_string()];
        assert_eq!(parse_args(&join_args(&args)).unwrap(), args);
        assert!(parse_args("'sin cerrar").is_err());
        assert!(parse_args("  ").unwrap().is_empty());
    }

    #[test]
    fn drop_positions() {
        // Dropping on either side of itself changes nothing.
        assert_eq!(drop_index(2, 2, false), 2);
        assert_eq!(drop_index(2, 2, true), 2);
        assert_eq!(drop_index(2, 1, true), 2);
        assert_eq!(drop_index(2, 3, false), 2);
        // Upwards and downwards.
        assert_eq!(drop_index(3, 0, false), 0);
        assert_eq!(drop_index(3, 0, true), 1);
        assert_eq!(drop_index(0, 3, false), 2);
        assert_eq!(drop_index(0, 3, true), 3);
    }

    #[test]
    fn moves_items() {
        let mut v = vec!['a', 'b', 'c', 'd'];
        assert!(move_item(&mut v, 3, 0));
        assert_eq!(v, ['d', 'a', 'b', 'c']);
        assert!(move_item(&mut v, 0, 2));
        assert_eq!(v, ['a', 'b', 'd', 'c']);
        assert!(!move_item(&mut v, 1, 1));
        assert!(!move_item(&mut v, 4, 0));
        assert!(!move_item(&mut v, 0, 4));
        assert_eq!(v, ['a', 'b', 'd', 'c']);
    }
}
