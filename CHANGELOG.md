# Changelog

*[Leer en español](CHANGELOG.es.md)*

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/).

## [0.8.0] - 2026-12-10

### Added

- *About* page in the preferences: icon, name, developer, version (click it to
  copy it) and description; links to the website, to report an issue, to the
  release notes and to the user manual; the application ID, the GTK and
  libadwaita versions in use and the license.
- The top bar icon's menu ends with the installed version (not clickable).

### Changed

- The preferences window is a little wider, so that the four page names fit.

## [0.7.0] - 2026-12-10

### Added

- Browsers, profiles and rules can be reordered in the preferences by dragging
  a row by the grip on its left and dropping it above or below another one. A
  line shows where it will land, and the page scrolls when you drag near its
  top or bottom edge. The arrows still work.

### Fixed

- The tooltips of the move up, move down and delete buttons showed in Spanish
  in the English interface.

## [0.6.0] - 2026-12-04

### Added

- Top bar icon (in GNOME, through the AppIndicator extension) with **Open a
  Link…**, **Preferences** and **Hide Icon**; double or middle click opens a
  link too. It starts at login and is turned on and off in *Preferences →
  General → Top Bar*. `make install` turns it on; `--tray` runs it.
- The selector opened without a link (from the icon, the launcher's *Open a
  Link…* or `--ask`) fills in the link found in the clipboard: a URL, a host
  such as `github.com/valenciaj`, or the first `http(s)://` link inside some
  copied text.
- `Ctrl+L` in the selector goes to the link field.
- Symbolic application icon.

## [0.5.0] - 2026-12-02

### Added

- The application is translated: English by default and Spanish, following the
  desktop language (`LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG`). Translations
  are gettext catalogues in `po/`, embedded in the binary.
- Bilingual documentation: `README.md` and `CHANGELOG.md` in English with
  Spanish `.es.md` copies, and the example configuration in both languages.
- User manual in English and Spanish, as Markdown and PDF (`docs/manual/`),
  with screenshots; `make manual` builds it.
- Reproducible screenshots with demo data (`make screenshots`).
- `make install-desktop-shortcut`: a launcher on the desktop.

### Changed

- The configuration file path is shown abbreviated with `~/`.

### Fixed

- A session with `GDK_BACKEND` or `BROADWAY_DISPLAY` counts as a graphical
  session.
- The quotes around a rule pattern are translated («…» in Spanish).

## [0.4.0] - 2026-12-02

### Added

- "Remember" in the selector can create a prefix rule: the new "Apply to" row
  (`Alt+A`) offers the domain or the URL up to the first or second path
  segment (`github.com/valenciaj/…`).

## [0.3.0] - 2026-12-02

### Added

- URL prefix rules (`kind = "prefix"`), simpler than a regular expression to
  route specific paths such as GitHub users or organisations. They respect
  path segments (`github.com/valenciaj` does not match
  `github.com/valenciaj-labs`); a trailing `*` makes them literal prefixes.

## [0.2.1] - 2026-12-02

### Fixed

- `--set-default` and `--unset-default` (and therefore `make install` and
  `make uninstall`) opened the preferences instead of changing the default
  browser.
- Browser launchers that declare no `MimeType` but accept URLs, such as a
  hand-made "Brave (Tor)" `.desktop` file with `--tor`, are detected.

## [0.2.0] - 2026-12-02

### Added

- Preferences window (`--preferences`, gear button or `Ctrl+,` in the
  selector):
  - System default browser: use the selector or restore the previous one.
  - Selector options and access to the configuration file.
  - Entries: reorder, rename and hide.
  - Custom instances: create, edit and delete (with undo).
  - Rules: create, edit, reorder, enable and delete, with live validation,
    syntax help and URL testing.
- Launcher actions: "Open a Link…" and "Preferences".

### Changed

- Without a URL the preferences are opened; the empty selector moves to
  `--ask`.
- Saving the configuration keeps the comments at the top and in `[general]`.

## [0.1.0] - 2026-12-02

### Added

- Detection of browsers (system, Flatpak, Snap) and their profiles:
  Chromium-based via `Local State`, Firefox-based via `profiles.ini`.
- Custom instances with an isolated data directory, a profile or extra
  arguments.
- Domain rules (with wildcards) and regular expression rules; the first match
  wins.
- Selector window with an editable URL, tracking parameter removal, 1–9
  shortcuts, Ctrl+C to copy, Esc to cancel, private mode, new window and
  "Remember for this domain".
- CLI: `--ask`, `--browser`, `--private`, `--new-window`, `--new-tab`,
  `--dry-run`, `--list`, `--set-default`, `--unset-default` and
  `--config-path`.
- TOML configuration in `~/.config/gnome-browser-selector/config.toml`.
- `Makefile` to install in `~/.local` and register the default browser.

[0.8.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/valenciaj/gnome-browser-selector/releases/tag/v0.1.0
