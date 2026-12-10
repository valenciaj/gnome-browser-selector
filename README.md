# gnome-browser-selector

*[Leer en español](README.es.md)*

Browser selector for GNOME. It registers itself as the default web browser and,
every time a link is opened, decides which **browser, profile or instance**
opens it: automatically, following your rules, or by asking with a small
window when no rule matches.

Written in Rust with GTK 4 and libadwaita. Available in English and Spanish.

<p align="center">
  <img src="docs/screenshots/en/selector.png" alt="The selector" width="420">
</p>

**User manual:** [online](docs/manual/manual.en.md) ·
[PDF](docs/manual/gnome-browser-selector-manual.en.pdf)

## Features

- Detects the installed browsers (system packages, Flatpak and Snap) and their
  **profiles**: Chrome, Chromium, Brave, Edge, Vivaldi and Opera from
  `Local State`; Firefox, LibreWolf, Waterfox, Floorp and Zen from
  `profiles.ini`. Hand-made launchers such as "Brave (Tor)" are detected too.
- **Custom instances**: a browser with its own isolated data directory, or a
  profile or browser with extra arguments.
- **Rules** by domain (with wildcards), by URL prefix (e.g. a GitHub user or
  organisation) or by regular expression, with private mode and new tab or
  window.
- **Top bar icon** to open a link you type or have just copied (it is taken
  from the clipboard), or the preferences.
- Selector window: editable URL with tracking parameter removal, keys **1–9**,
  **Ctrl+C** to copy the link instead of opening it, **Esc** to cancel, and
  **"Remember this choice"** for the domain or a URL prefix.
- **Preferences** to reorder (by dragging or with the arrows), rename and hide
  entries, manage instances and rules, test which rule applies to a URL, and
  set or restore the default browser. An *About* page shows the version and
  the project's links.
- Works from the **command line**, directly or through `xdg-open`, `gio open`,
  `$BROWSER` and `sensible-browser`. When a rule matches, links open instantly
  (GTK is not even loaded).

## Installation

Requirements (Ubuntu/Debian):

```sh
sudo apt install build-essential libgtk-4-dev libadwaita-1-dev
# Rust ≥ 1.88 (https://rustup.rs)
```

Build, install in `~/.local`, make it the default web browser and show its
icon in the top bar:

```sh
make install
make install-desktop-shortcut   # optional: launcher on the desktop
```

The previous default browser is remembered; `make uninstall` restores it. In
GNOME the top bar icon needs the AppIndicator extension (enabled by default in
Ubuntu).

Other targets: `make test`, `make check` (tests, rustfmt and clippy),
`make manual` (PDF manuals, needs pandoc and XeLaTeX), `make screenshots`,
`make set-default`, `make unset-default`, `make install-alternatives`.

## Usage

Click a link in any application and the selector appears (or a rule applies).
To open a link yourself, copy it and choose **Open a Link…** in the top bar
icon: the selector comes up with the copied link filled in.

| Key | Action |
|---|---|
| `1` … `9` | Open with that entry |
| Arrows + `Enter` | Move and open |
| `Ctrl+C` | Copy the link and close |
| `Ctrl+L` | Go to the link field |
| `Esc` | Cancel (or go to the next link) |
| `Alt+P` / `Alt+N` / `Alt+R` / `Alt+A` | Private / new window / remember / apply to |
| `Ctrl+,` | Preferences |

### Preferences

| General | Browsers | Rules |
|---|---|---|
| ![General](docs/screenshots/en/prefs-general.png) | ![Browsers](docs/screenshots/en/prefs-browsers.png) | ![Rules](docs/screenshots/en/prefs-rules.png) |

### Command line

```text
gnome-browser-selector [OPTIONS] [URL]...

  -a, --ask            Always show the selector, ignoring the rules
  -b, --browser <ID>   Open directly with this entry (see --list)
  -p, --private        Open in private / incognito mode
  -w, --new-window     Open in a new window
  -t, --new-tab        Open in a new tab
  -n, --dry-run        Show what would happen without opening anything
  -l, --list           List the available browsers, profiles and instances
      --set-default    Make the selector the default web browser
      --unset-default  Restore the previous default web browser
      --config-path    Show the path of the configuration file
      --preferences    Open the preferences window
      --tray           Show the icon in the top bar
```

Without URLs the preferences are opened; `--ask` without URLs shows the
selector with the link in the clipboard, or an empty field to type one.

## Rules

Rules are evaluated **from top to bottom** and the **first match wins**; if
none matches, the selector is shown.

```toml
[[rules]]
kind = "prefix"                    # "domain" (default), "prefix" or "regex"
pattern = "github.com/valenciaj"
entry = "google-chrome/Profile 2"  # id from --list
private = false                    # optional
open_in = "default"                # optional: "default", "tab" or "window"
```

| Kind | Pattern | Matches | Does not match |
|---|---|---|---|
| `domain` | `*.valenciaj.example` | `valenciaj.example`, `www.valenciaj.example` | `notvalenciaj.example` |
| `domain` | `dev-*.foo.com` | `dev-api.foo.com` | `prod-api.foo.com` |
| `prefix` | `github.com/valenciaj` | `github.com/valenciaj/dotfiles` | `github.com/valenciaj-labs` |
| `prefix` | `github.com/valen*` | `github.com/valenciaj-labs` | `github.com/other` |
| `regex` | `^https://github\.com/valenciaj-labs/` | `https://github.com/valenciaj-labs/x` | `https://github.com/valenciaj/x` |

- **domain** compares only the host; a leading `*.` means "the domain and its
  subdomains", any other `*` stays inside one label.
- **prefix** compares the start of the URL, case-insensitively, for `http` and
  `https` unless a scheme is given, and respects path segments; a trailing `*`
  makes it a literal prefix.
- **regex** is matched against the whole URL, case-insensitively.

Test them with `gnome-browser-selector --dry-run URL` or with *Test a URL* in
the preferences. The [manual](docs/manual/manual.en.md#rules) explains them in
detail.

## Configuration

`~/.config/gnome-browser-selector/config.toml` — everything can be edited from
the preferences or by hand. See the commented example
[`data/config.example.toml`](data/config.example.toml).

## Translations

The interface follows the desktop language (`LANGUAGE`, `LC_ALL`,
`LC_MESSAGES`, `LANG`). Messages are written in English in the code and
translated in gettext catalogues under [`po/`](po/); a test checks that every
message has a translation.

## Limitations

- Choosing a specific window that is already open is not possible on Wayland;
  you can choose a new tab or a new window.
- The application that opened a link is unknown, so rules only see the URL.
- GNOME decides where the selector window appears.

## License

[MIT](LICENSE) © 2026 Javier Valencia
