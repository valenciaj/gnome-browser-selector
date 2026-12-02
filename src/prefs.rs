//! Preferences dialog: default browser, entries, instances and rules.
//!
//! Every change is saved to the configuration file immediately.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::browsers::{Catalog, Entry, Family, Target};
use crate::config::{self, Config, EntryOverride, InstanceConfig, OpenIn, RuleConfig, RuleKind};
use crate::default_browser;
use crate::rules::{self, Rule};
use crate::urlutil;

const EXAMPLE_URL: &str =
    "https://github.com/valenciaj/gnome-browser-selector/blob/main/data/config.example.toml";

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
        prefs.dialog.present(None::<&gtk::Widget>);
        prefs
    }

    fn new() -> Rc<Self> {
        let path = config::config_path();
        let (config, load_error) = match Config::load_from(&path) {
            Ok(c) => (c, None),
            Err(e) => (Config::default(), Some(format!("{e:#}"))),
        };

        let dialog = adw::PreferencesDialog::builder().title("Preferencias").search_enabled(true).build();

        // --- General -------------------------------------------------------
        let general = page("general", "General", "emblem-system-symbolic");

        if let Some(err) = &load_error {
            let g = group("No se puede editar la configuración", None);
            let row = adw::ActionRow::builder()
                .title("El fichero tiene errores; corrígelo a mano y vuelve a abrir las preferencias")
                .subtitle(err)
                .use_markup(false)
                .subtitle_selectable(true)
                .css_classes(["error"])
                .build();
            g.add(&row);
            general.add(&g);
        }

        let g = group("Navegador predeterminado", None);
        let default_button = gtk::Button::builder().valign(gtk::Align::Center).build();
        let default_row = adw::ActionRow::builder().title("Navegador predeterminado del sistema").build();
        default_row.add_suffix(&default_button);
        g.add(&default_row);
        general.add(&g);

        let g = group("Selector", None);
        let strip_row = adw::SwitchRow::builder()
            .title("Quitar siempre los parámetros de rastreo")
            .subtitle("utm_*, fbclid, gclid… se eliminan antes de aplicar las reglas y abrir")
            .active(config.general.strip_tracking)
            .build();
        let remember_row = adw::SwitchRow::builder()
            .title("Marcar «Recordar para este dominio» por defecto")
            .active(config.general.remember_by_default)
            .build();
        g.add(&strip_row);
        g.add(&remember_row);
        general.add(&g);

        let g = group(
            "Fichero de configuración",
            Some(
                "Los cambios hechos aquí se guardan al momento. Los comentarios dentro de entradas, \
                 instancias y reglas no se conservan al guardar desde aquí.",
            ),
        );
        let open_button = gtk::Button::builder().label("Abrir").valign(gtk::Align::Center).build();
        let file_row = adw::ActionRow::builder()
            .title(path.display().to_string())
            .use_markup(false)
            .title_selectable(true)
            .build();
        file_row.add_suffix(&open_button);
        g.add(&file_row);
        general.add(&g);

        // --- Browsers --------------------------------------------------------
        let browsers_page = page("browsers", "Navegadores", "web-browser-symbolic");
        let entries_group = group(
            "Navegadores y perfiles",
            Some(
                "Orden y nombres en el selector. Las entradas ocultas no aparecen en el selector, \
                 pero las reglas pueden seguir usándolas. Pulsa una fila para cambiarle el nombre.",
            ),
        );
        let reset_button = gtk::Button::builder()
            .label("Restablecer")
            .tooltip_text("Orden, nombres y visibilidad originales")
            .valign(gtk::Align::Center)
            .css_classes(["flat"])
            .build();
        entries_group.set_header_suffix(Some(&reset_button));
        browsers_page.add(&entries_group);

        let instances_group = group(
            "Instancias propias",
            Some(
                "Un navegador con sus propios datos (no comparte sesión, cookies ni extensiones con \
                 el resto), o un perfil con argumentos extra.",
            ),
        );
        let add_instance = add_button("Añadir instancia");
        instances_group.set_header_suffix(Some(&add_instance));
        let instances_placeholder = placeholder("No hay instancias propias");
        browsers_page.add(&instances_group);

        // --- Rules -----------------------------------------------------------
        let rules_page = page("rules", "Reglas", "view-list-symbolic");
        let g = group("Probar una URL", Some("Comprueba qué regla se aplicaría a un enlace."));
        let test_row = adw::EntryRow::builder().title("URL").build();
        let test_result = adw::ActionRow::builder().use_markup(false).build();
        g.add(&test_row);
        g.add(&test_result);
        rules_page.add(&g);

        let rules_group = group(
            "Reglas",
            Some(
                "Se evalúan de arriba abajo y gana la primera que coincide. Si ninguna coincide, \
                 se muestra el selector.",
            ),
        );
        let add_rule = add_button("Añadir regla");
        rules_group.set_header_suffix(Some(&add_rule));
        let rules_placeholder =
            placeholder("No hay reglas. Añade una o marca «Recordar para este dominio» en el selector.");
        rules_page.add(&rules_group);

        dialog.add(&general);
        dialog.add(&browsers_page);
        dialog.add(&rules_page);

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
        open_button.connect_clicked(move |_| p.open_file());
        let p = prefs.clone();
        reset_button.connect_clicked(move |_| p.reset_entries());
        let p = prefs.clone();
        add_instance.connect_clicked(move |_| p.instance_dialog(None));
        let p = prefs.clone();
        add_rule.connect_clicked(move |_| p.rule_dialog(None));
        let p = prefs.clone();
        prefs.test_row.connect_changed(move |_| p.update_test());

        prefs.reload_catalog();
        prefs.refresh_default();
        prefs.refresh_entries(None);
        prefs.refresh_instances();
        prefs.refresh_rules(None);
        prefs
    }

    // --- State -------------------------------------------------------------

    fn toast(&self, msg: &str) {
        self.dialog.add_toast(adw::Toast::builder().title(glib::markup_escape_text(msg)).timeout(5).build());
    }

    fn toast_with_undo(self: &Rc<Self>, msg: &str, undo: impl Fn(&mut Config) + 'static) {
        let toast = adw::Toast::builder()
            .title(glib::markup_escape_text(msg))
            .button_label("Deshacer")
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
            self.toast("El fichero de configuración tiene errores; corrígelo antes de editar");
            return;
        }
        change(&mut self.config.borrow_mut());
        if let Err(e) = config::save_to(&self.path, &self.config.borrow()) {
            self.toast(&format!("No se pudo guardar: {e:#}"));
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
            self.default_row.set_subtitle("Este selector");
            let prev = default_browser::previous_default();
            button.set_visible(prev.is_some());
            button.set_label("Restaurar el anterior");
            button.set_tooltip_text(prev.map(|p| app_name(&p)).as_deref());
        } else {
            let current = default_browser::current_default().map(|id| app_name(&id));
            self.default_row.set_subtitle(current.as_deref().unwrap_or("Ninguno"));
            button.set_visible(true);
            button.set_label("Usar el selector");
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

    fn open_file(&self) {
        if !self.path.exists() {
            let header =
                format!("# Configuración de gnome-browser-selector.\n# Ejemplo comentado: {EXAMPLE_URL}\n");
            let created = self
                .path
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&self.path, header));
            if let Err(e) = created {
                self.toast(&format!("No se pudo crear el fichero: {e}"));
                return;
            }
        }
        let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(&self.path)));
        let parent = self.dialog.root().and_downcast::<gtk::Window>();
        launcher.launch(parent.as_ref(), gio::Cancellable::NONE, |res| {
            if let Err(e) = res {
                eprintln!("error: no se pudo abrir la configuración: {e}");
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
            let switch = gtk::Switch::builder()
                .active(!e.hidden)
                .valign(gtk::Align::Center)
                .tooltip_text("Mostrar en el selector")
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
        let alert =
            adw::AlertDialog::builder().heading("Cambiar nombre").body(&id).extra_child(&entry).build();
        alert.add_responses(&[("cancel", "_Cancelar"), ("reset", "_Original"), ("save", "_Guardar")]);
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
        alert.present(Some(&self.dialog));
    }

    fn reset_entries(self: &Rc<Self>) {
        let old = self.config.borrow().entries.clone();
        if old.is_empty() {
            return;
        }
        self.update(|c| c.entries.clear());
        self.toast_with_undo("Orden y nombres restablecidos", move |c| c.entries = old.clone());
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
                None => format!("⚠ navegador «{}» no encontrado", inst.browser),
            }];
            if let Some(d) = &inst.data_dir {
                parts.push(format!("datos: {d}"));
            }
            if let Some(p) = &inst.profile {
                parts.push(format!("perfil: {p}"));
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
            let delete = icon_button("user-trash-symbolic", "Eliminar");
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
        let mut msg = format!("Instancia «{}» eliminada", inst.label);
        if used > 0 {
            msg.push_str(&format!(" ({used} regla(s) apuntaban a ella)"));
        }
        self.toast_with_undo(&msg, move |c| {
            let at = i.min(c.instances.len());
            c.instances.insert(at, inst.clone());
        });
    }

    fn instance_dialog(self: &Rc<Self>, index: Option<usize>) {
        let existing = index.and_then(|i| self.config.borrow().instances.get(i).cloned());
        let catalog = self.catalog.borrow();

        let label_row = adw::EntryRow::builder().title("Nombre").build();
        // Browsers (plus the configured one if it's missing).
        let mut browser_ids: Vec<String> = catalog.browsers.iter().map(|b| b.id.clone()).collect();
        let mut browser_names: Vec<String> = catalog.browsers.iter().map(|b| b.name.clone()).collect();
        if let Some(e) = &existing
            && !browser_ids.contains(&e.browser)
        {
            browser_ids.push(e.browser.clone());
            browser_names.push(format!("⚠ {} (no encontrado)", e.browser));
        }
        let browser_row = combo_row("Navegador", &browser_names);
        let mode_row = combo_row(
            "Tipo",
            &["Datos aislados", "Perfil existente con argumentos", "Navegador con argumentos"],
        );
        let dir_row = adw::EntryRow::builder().title("Directorio de datos").build();
        let pick = icon_button("folder-open-symbolic", "Elegir carpeta");
        dir_row.add_suffix(&pick);
        let profile_row =
            adw::EntryRow::builder().title("Perfil (carpeta en Chromium, nombre en Firefox)").build();
        let args_row = adw::EntryRow::builder().title("Argumentos extra").build();
        let id_row = adw::ActionRow::builder().title("Identificador").use_markup(false).build();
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
            Some(
                "Los directorios de datos vacíos se crean al abrir el primer enlace. Los argumentos \
                 usan la sintaxis de la shell.",
            ),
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
        let title = if existing.is_some() { "Editar instancia" } else { "Nueva instancia" };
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
                    return Err("Escribe un nombre".into());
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
                            return Err("Indica el perfil".into());
                        }
                        profile = Some(pr);
                    }
                    _ => {}
                }
                if family == Some(Family::Other) && (data_dir.is_some() || profile.is_some()) {
                    return Err("Este navegador no admite perfiles ni datos aislados; usa «Navegador con \
                                argumentos»"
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
            let chooser = gtk::FileDialog::builder().title("Directorio de datos").modal(true).build();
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
        dialog.present(Some(&self.dialog));
    }

    // --- Rules -------------------------------------------------------------

    /// "Label — Browser" for an entry id, if it exists.
    fn entry_name(&self, id: &str) -> Option<String> {
        self.catalog.borrow().find(id).map(|e| entry_name(&e))
    }

    fn describe_rule(&self, rule: &RuleConfig) -> String {
        let mut parts = Vec::new();
        let kind = match rule.kind {
            RuleKind::Domain => "Dominio",
            RuleKind::Prefix => "Prefijo",
            RuleKind::Regex => "Expresión regular",
        };
        let what =
            if rule.name.is_some() { format!("{kind} «{}»", rule.pattern) } else { kind.to_string() };
        parts.push(match self.entry_name(&rule.entry) {
            Some(n) => format!("{what} → {n}"),
            None => format!("{what} → ⚠ «{}» no encontrada", rule.entry),
        });
        if rule.private {
            parts.push("privado".into());
        }
        match rule.open_in {
            OpenIn::Default => {}
            OpenIn::Tab => parts.push("pestaña nueva".into()),
            OpenIn::Window => parts.push("ventana nueva".into()),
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
                    Some("La entrada de destino no existe; la regla se ignora".to_string())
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
            if !rule.enabled {
                row.add_css_class("dim-label");
            }
            let switch = gtk::Switch::builder()
                .active(rule.enabled)
                .valign(gtk::Align::Center)
                .tooltip_text("Activada")
                .build();
            let (up, down) = move_buttons(i, n);
            let delete = icon_button("user-trash-symbolic", "Eliminar");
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

    fn delete_rule(self: &Rc<Self>, i: usize) {
        let Some(rule) = self.config.borrow().rules.get(i).cloned() else { return };
        self.update(|c| {
            c.rules.remove(i);
        });
        self.toast_with_undo(&format!("Regla «{}» eliminada", rule.pattern), move |c| {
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
            r.set_title("Escribe una URL para ver qué regla se aplicaría");
            r.set_subtitle("");
            return;
        }
        let url = match urlutil::normalize_arg(&text) {
            Ok(u) => u,
            Err(e) => {
                r.set_title("URL no válida");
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
                r.set_title(&format!("Regla {}: «{}»", rule.index, rule.config.pattern));
                let mut s = format!("Se abrirá con {}", entry_name(&entry));
                if rule.config.private {
                    s.push_str(", en modo privado");
                }
                match rule.config.open_in {
                    OpenIn::Window => s.push_str(", en ventana nueva"),
                    OpenIn::Tab => s.push_str(", en pestaña nueva"),
                    OpenIn::Default => {}
                }
                r.set_subtitle(&s);
            }
            None => {
                r.set_title("Ninguna regla coincide");
                r.set_subtitle("Se mostrará el selector");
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
            .map(|e| if e.hidden { format!("{} (oculta)", entry_name(e)) } else { entry_name(e) })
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
            names.push(format!("⚠ {} (no encontrada)", rule.entry));
        }

        let kind_row = combo_row("Tipo", &["Dominio", "Prefijo de URL", "Expresión regular"]);
        kind_row.set_selected(match rule.kind {
            RuleKind::Domain => 0,
            RuleKind::Prefix => 1,
            RuleKind::Regex => 2,
        });
        let pattern_row = adw::EntryRow::builder().title("Patrón").text(&rule.pattern).build();
        let entry_row = combo_row("Abrir con", &names);
        entry_row.set_enable_search(true);
        entry_row.set_selected(ids.iter().position(|i| *i == rule.entry).unwrap_or(0) as u32);
        let private_row =
            adw::SwitchRow::builder().title("Modo privado / incógnito").active(rule.private).build();
        let open_row = combo_row("Abrir en", &["Lo que haga el navegador", "Pestaña nueva", "Ventana nueva"]);
        open_row.set_selected(match rule.open_in {
            OpenIn::Default => 0,
            OpenIn::Tab => 1,
            OpenIn::Window => 2,
        });
        let name_row = adw::EntryRow::builder()
            .title("Descripción (opcional)")
            .text(rule.name.as_deref().unwrap_or(""))
            .build();
        let enabled_row = adw::SwitchRow::builder().title("Activada").active(rule.enabled).build();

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
        let test_group = group("Probar", None);
        let test_row = adw::EntryRow::builder().title("URL de prueba").build();
        let test_result = adw::ActionRow::builder().use_markup(false).build();
        test_group.add(&test_row);
        test_group.add(&test_result);

        let content = adw::PreferencesPage::new();
        content.add(&pattern_group);
        content.add(&target_group);
        content.add(&test_group);
        let title = if existing.is_some() { "Editar regla" } else { "Nueva regla" };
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
                        "Se compara con el dominio del enlace. «valenciaj.example»: solo ese dominio. \
                         «*.valenciaj.example»: el dominio y sus subdominios. «dev-*.foo.com»: «*» dentro \
                         de una parte del nombre, sin cruzar puntos."
                    }
                    RuleKind::Prefix => {
                        "Comienzo de la URL, sin distinguir mayúsculas; sin «https://» vale para http y \
                         https. «github.com/valenciaj»: esa organización y lo que cuelga de ella, pero no \
                         «github.com/valenciaj-labs». Termina en «*» para un prefijo literal."
                    }
                    RuleKind::Regex => {
                        "Expresión regular sobre la URL completa, sin distinguir mayúsculas. \
                         Ejemplo: ^https://github\\.com/valenciaj-labs/"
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
                                test_result.set_title("✔ Coincide");
                            } else {
                                test_result.set_title("✘ No coincide");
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
        dialog.present(Some(&self.dialog));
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
        .child(&adw::ButtonContent::builder().icon_name("list-add-symbolic").label("Añadir").build())
        .tooltip_text(tooltip)
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    b.update_property(&[gtk::accessible::Property::Label(tooltip)]);
    b
}

fn move_buttons(i: usize, n: usize) -> (gtk::Button, gtk::Button) {
    let up = icon_button("go-up-symbolic", "Subir");
    let down = icon_button("go-down-symbolic", "Bajar");
    up.set_sensitive(i > 0);
    down.set_sensitive(i + 1 < n);
    (up, down)
}

fn combo_row(title: &str, items: &[impl AsRef<str>]) -> adw::ComboRow {
    let items: Vec<&str> = items.iter().map(AsRef::as_ref).collect();
    adw::ComboRow::builder().title(title).model(&gtk::StringList::new(&items)).build()
}

/// A dialog with Cancel/Save buttons around `content`.
fn form_dialog(title: &str, content: &adw::PreferencesPage) -> (adw::Dialog, gtk::Button) {
    let cancel = gtk::Button::with_mnemonic("_Cancelar");
    let save = gtk::Button::builder()
        .label("_Guardar")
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
        s.push_str(" (aislada)");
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
        .map_err(|e| format!("Argumentos no válidos: {e}"))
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
    if out.is_empty() { "instancia".into() } else { out }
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
        assert_eq!(slug("???"), "instancia");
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
}
