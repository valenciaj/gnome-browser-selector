*[Leer en español](manual.es.md) · [PDF](gnome-browser-selector-manual.en.pdf)*

# Introduction

**gnome-browser-selector** registers itself as the default web browser in
GNOME. Every time a link is opened — from a chat, an e-mail, a terminal or any
other application — it decides which **browser, profile or instance** opens it:

- automatically, following your **rules** (for example, everything under
  `github.com/valenciaj` goes to the "Open source" Chrome profile), or
- by showing a small **selector** window when no rule matches.

It is written in Rust with GTK 4 and libadwaita, it is available in English and
Spanish, and it can be used both from the desktop and from the command line.

![The selector, shown when no rule matches a link](../screenshots/en/selector.png)

# Installation

## Requirements

- GNOME (Wayland or X11). Other desktops work as long as they follow the
  freedesktop.org standards for default applications.
- To build it: Rust 1.88 or newer (<https://rustup.rs>), GTK 4.14 or newer
  and libadwaita 1.5 or newer, with their development files.

On Ubuntu or Debian:

```sh
sudo apt install build-essential libgtk-4-dev libadwaita-1-dev
```

## Installing

From the project directory:

```sh
make install
```

This builds the program, installs it in `~/.local` (no root needed), makes it
the **default web browser** and shows its [icon in the top
bar](#top-bar-icon). The browser that was the default until then is
remembered, so that it can be restored later.

To also get a launcher on the desktop:

```sh
make install-desktop-shortcut
```

## Uninstalling

```sh
make uninstall
```

The previous default browser is restored, and the installed files and the top
bar icon are removed.
Your configuration (`~/.config/gnome-browser-selector`) is kept.

# First steps

1. Install it with `make install`.
2. Click any link in another application: the selector appears.
3. Press the number of the browser you want, or click it.
4. Tick **Remember this choice** when a site should always open in the same
   place: next time it opens directly, without asking.
5. To open a link yourself, copy it and choose **Open a Link…** in the top bar
   icon.

Run `gnome-browser-selector --list` to see the browsers and profiles that were
detected, and open the preferences (from the application menu, or with
`gnome-browser-selector --preferences`) to rename, reorder or hide them.

# The selector

The selector shows the link, the list of browsers and profiles, and a few
options.

![The selector](../screenshots/en/selector.png)

- **Link**: the URL that is going to be opened. It can be edited before
  choosing. When it contains tracking parameters (`utm_*`, `fbclid`,
  `gclid`…), a button next to it removes them. When the selector is opened
  without a link (from the top bar icon or with `--ask`), the link in the
  clipboard is filled in: the field then reads *Link (from the clipboard)*.
- **Browser list**: each row is a browser, a profile or a custom instance. The
  first nine have a number: press it to open the link there.
- **Private / incognito mode**: opens the link in a private window.
- **Open in a new window**: instead of a new tab in an existing window.
- **Remember this choice**: also creates a rule, so that next time the link
  opens directly (see below).
- **Apply to**: what the remembered rule covers (the whole domain, or only part
  of the path).

The gear button in the header bar opens the preferences, and the copy button
copies the link to the clipboard instead of opening it.

## Keyboard

| Key | Action |
|---|---|
| `1` … `9` | Open with that entry |
| Arrows, `Enter` | Move through the list and open |
| `Ctrl+C` | Copy the link and close |
| `Esc` | Cancel (or skip to the next link when there are several) |
| `Alt+P` | Private mode on/off |
| `Alt+N` | New window on/off |
| `Alt+R` | Remember this choice on/off |
| `Alt+A` | Choose what the remembered rule applies to |
| `Enter` in the link field | Go to the browser list |
| `Ctrl+L` | Go to the link field |
| `Ctrl+,` | Open the preferences |

When several links are opened at once, the selector shows them one after
another ("1 of 3" in the title).

## Remember this choice

When **Remember this choice** is ticked, opening the link also adds a rule at
the **end** of the rule list, with the chosen browser and options (private
mode, new window). It goes at the end because, if the selector appeared, no
earlier rule matched, so it cannot override any of them.

If the link has a path, **Apply to** lets you choose the scope of the rule.
For `https://github.com/valenciaj/gnome-browser-selector/pulls`:

| Option | Rule created |
|-----|-----|
| All of github.com (default) | domain `github.com` |
| github.com/valenciaj/… | prefix `github.com/valenciaj` |
| github.com/valenciaj/gnome-browser-selector/… | prefix `github.com/valenciaj/gnome-browser-selector` |

The rules can be edited afterwards in the preferences.

# Top bar icon

An icon in the top bar opens a link without waiting for another application
to open it: one you type, or one you have just copied.

- **Left click** shows its menu:
  - **Open a Link…** opens the selector. If the clipboard holds a link (a URL,
    a host such as `github.com/valenciaj`, or some text with an `https://…`
    link inside), it is already filled in and the browser list has the focus,
    so `1`…`9` open it right away. Otherwise type or paste the link.
  - **Preferences** opens the preferences.
  - **Hide Icon** removes the icon, also from the next sessions. Turn it back
    on in *Preferences → General → Top Bar*.
  - The last line shows the installed version; it cannot be clicked.
- **Double click** or **middle click**: the same as *Open a Link…*.

![The selector opened from the top bar icon, with the copied link](../screenshots/en/selector-clipboard.png)

`make install` turns it on, and from then on it starts with every session. In
GNOME the icon is shown by the *AppIndicator* extension (*Ubuntu
AppIndicators* in Ubuntu, enabled by default). GNOME turns extensions off while
the screen is locked; the icon comes back by itself when it is unlocked.

*Open a Link…* is also in the launcher's menu (right click on the application
icon in the dock or the application grid), and `gnome-browser-selector --ask`
does the same from a terminal.

# Rules

Rules decide, without asking, where a link opens.

- They are evaluated **in order, from top to bottom**, and the **first** one
  that matches wins.
- Disabled rules are skipped.
- A rule whose target browser or profile no longer exists is ignored (with a
  warning) and evaluation continues with the next one.
- If no rule matches, the selector is shown.

Each rule has a **type**, a **pattern**, a **target** (a browser, profile or
instance) and optionally **private mode** and **open in** (tab or window).

There are three types of rules.

## Domain

Compares only the **host** of the link: the scheme, port, path and query are
ignored. It is case-insensitive, and international domain names are compared in
their normalised form (punycode).

| Pattern | Matches | Does not match |
|-----|------|-----|
| `valenciaj.example` | `valenciaj.example` | `www.valenciaj.example` |
| `*.valenciaj.example` | `valenciaj.example`, `www.valenciaj.example`, `a.b.valenciaj.example` | `notvalenciaj.example` |
| `*.google.*` | `docs.google.com`, `google.es` | `google.evil.com.xx` |
| `mail.*.com` | `mail.foo.com` | `mail.foo.bar.com` |
| `dev-*.foo.com` | `dev-api.foo.com` | `prod-api.foo.com` |
| `*` | any host | — |

- A leading `*.` means "this domain and any subdomain of it".
- Any other `*` is a wildcard **inside one label** of the name: it never
  crosses a dot.
- If you paste a whole URL as the pattern, only its host is used.

## URL prefix

Compares the **beginning of the link**. It is the simplest way to route
specific paths, such as GitHub users or organisations:

| Pattern | Matches | Does not match |
|-----|------|-----|
| `github.com/valenciaj` | `github.com/valenciaj`, `github.com/valenciaj/dotfiles`, `github.com/valenciaj?tab=stars` | `github.com/valenciaj-labs`, `gist.github.com/valenciaj` |
| `github.com/valenciaj/` | `github.com/valenciaj/dotfiles` | `github.com/valenciaj` |
| `github.com/valen*` | `github.com/valenciaj`, `github.com/valenciaj-labs` | `github.com/other` |
| `https://gitlab.com/group` | `https://gitlab.com/group/x` | `http://gitlab.com/group/x` |
| `github.com` | all of `github.com` | `github.com.evil.com`, `gist.github.com` |

- **Without a scheme** (`github.com/…`) it applies to both `http://` and
  `https://`; **with a scheme**, only to that one.
- It is **case-insensitive**, and the domain is normalised like in domain
  rules.
- It **respects path segments**: the prefix has to end where a segment of the
  link ends, so `github.com/valenciaj` does not catch `github.com/valenciaj-labs`.
- A `*` **at the end** turns it into a literal prefix that may stop in the
  middle of a segment. A `*` anywhere else is an error.

## Regular expression

A regular expression (syntax of the Rust `regex` crate,
<https://docs.rs/regex/latest/regex/#syntax>) matched against the **whole
link**. It is case-insensitive unless it starts with `(?-i)`.

```text
^https://github\.com/valenciaj-labs/
^https://docs\.example\.org/(private|internal)/
```

Use it only when a domain or a prefix is not enough.

## Testing rules

The **Rules** page of the preferences has a **Test a URL** field that tells
which rule would apply to a link and how it would be opened. From the command
line, `--dry-run` shows the same without opening anything:

```text
$ gnome-browser-selector --dry-run https://github.com/valenciaj/dotfiles
URL:      https://github.com/valenciaj/dotfiles
Rule:     #1 prefix "github.com/valenciaj" → google-chrome/Profile 2
Entry:    google-chrome/Profile 2 (Open source)
Command:  /usr/bin/google-chrome-stable '--profile-directory=Profile 2' https://github.com/valenciaj/dotfiles
```

# Preferences

The preferences window is opened from the gear button of the selector
(`Ctrl+,`), from the application menu or launcher, or with
`gnome-browser-selector --preferences`. Every change is saved immediately.

## General

![General page](../screenshots/en/prefs-general.png)

- **Default browser**: shows the system's default web browser. *Use the
  selector* makes this program the default; when it already is, *Restore the
  previous one* gives the role back to the browser you had before.
- **Always remove tracking parameters**: `utm_*`, `fbclid`, `gclid` and
  similar parameters are removed before applying the rules and opening.
- **Tick "Remember this choice" by default** in the selector.
- **Top bar**: shows or hides the [top bar icon](#top-bar-icon), now and at
  login.
- **Configuration file**: where the settings are stored, with a button to
  open it in a text editor.

## Browsers

![Browsers page](../screenshots/en/prefs-browsers.png)

**Browsers and profiles** lists every entry of the selector:

- the switch shows or hides it in the selector (hidden entries can still be
  used by rules),
- the order changes by dragging a row by the grip on its left (⠿) and
  dropping it above or below another one, or with the arrows,
- clicking a row renames it (*Original* restores the detected name),
- *Reset* restores the original order, names and visibility.

**Custom instances** are entries you create yourself (see *Browsers, profiles
and instances*).

![Editing a custom instance](../screenshots/en/instance-dialog.png)

## Rules

![Rules page](../screenshots/en/prefs-rules.png)

- **Test a URL** shows which rule would apply to a link.
- The rule list can be reordered by dragging a row by its grip or with the
  arrows, enabled or disabled with the switch, and edited by clicking a row. A
  warning icon marks rules with an invalid pattern or whose target no longer
  exists.
- Deleting a rule or an instance can be undone from the notification that
  appears.

![Editing a rule](../screenshots/en/rule-dialog.png)

The rule editor checks the pattern while you type, explains the syntax of the
chosen type and has its own test field.

## About

![About page](../screenshots/en/prefs-about.png)

The application's name, developer, version and description. Click the version
to copy it, for example to include it when reporting a problem. Below are
links to the website, to report an issue, to the release notes and to this
manual (they open in the browser), and the application ID, the versions of GTK
and libadwaita in use and the license.

# Browsers, profiles and instances

## Detection

The program looks for the applications registered to open web links
(`x-scheme-handler/http` and `https`), and also for launchers in the
*WebBrowser* category that accept a URL (`%u` or `%U` in their `Exec` line).
This covers browsers installed as system packages, Flatpak and Snap, and
hand-made launchers such as a "Brave (Tor)" one running
`brave-browser --tor %U`.

Duplicates are merged (for example, `google-chrome.desktop` and the hidden
`com.google.Chrome.desktop` alias). Web-app shortcuts (`chrome --app-id=…`) are
not browsers and are left out.

For known browsers the **profiles** are read as well:

- Chromium-based browsers (Chrome, Chromium, Brave, Edge, Vivaldi, Opera), from
  their `Local State` file.
- Firefox-based browsers (Firefox, LibreWolf, Waterfox, Floorp, Zen), from
  `profiles.ini`.

A browser with a single profile appears as one entry; with several profiles,
there is one entry per profile. Your usual browser is listed first and the rest
alphabetically, unless you reorder them.

## Entry identifiers

Rules and the command line refer to entries by identifier
(`gnome-browser-selector --list` shows them all):

| Kind | Format | Example |
|-------|------|-----|
| Browser without profiles (or with one) | desktop file id | `brave-browser` |
| Chromium profile | `<browser>/<profile folder>` | `google-chrome/Profile 1` |
| Firefox profile | `<browser>/<profile name>` | `firefox/default-release` |
| Custom instance | the id you give it | `chrome-sandbox` |

A browser id (`google-chrome`) is also valid as a target when it has profiles:
it opens the browser without choosing a profile.

## Custom instances

A custom instance is an extra entry in the selector. There are three types:

- **Isolated data**: the browser runs with its own data directory, so it shares
  no session, cookies or extensions with the rest (`--user-data-dir` in
  Chromium browsers, `--profile` in Firefox). Useful for banking, testing or
  client accounts. The directory is created when it is first used.
- **Existing profile with arguments**: a detected profile plus extra
  command-line arguments.
- **Browser with arguments**: any browser with extra arguments, for example
  `--tor` or `--disable-extensions`.

## Private mode, tabs and windows

| | Chromium browsers | Firefox browsers |
|---|---|---|
| Private | `--incognito` (`--inprivate` in Edge) | `--private-window` |
| New window | `--new-window` | `--new-window` |
| New tab | default behaviour | `--new-tab` |

Browsers the program does not know open the link normally; private mode is not
available for them.

# Command line

```text
gnome-browser-selector [OPTIONS] [URL]...
```

| Option | Description |
|---|---|
| `-a`, `--ask` | Always show the selector, ignoring the rules |
| `-b`, `--browser <ID>` | Open directly with this entry, without rules or selector |
| `-p`, `--private` | Open in private / incognito mode |
| `-w`, `--new-window` | Open in a new window |
| `-t`, `--new-tab` | Open in a new tab |
| `-n`, `--dry-run` | Show what would happen without opening anything |
| `-l`, `--list` | List the available browsers, profiles and instances |
| `--set-default` | Make the selector the default web browser |
| `--unset-default` | Restore the previous default web browser |
| `--config-path` | Show the path of the configuration file |
| `--preferences` | Open the preferences window |
| `--tray` | Show the icon in the top bar (replaces a running one) |
| `-h`, `--help` / `-V`, `--version` | Help and version |

- URLs can be complete (`https://…`), bare domains (`example.com`, opened with
  `https://`; `localhost` with `http://`) or local files (`./index.html`).
- With several URLs, each one is handled on its own (rule or selector).
- Without URLs the preferences are opened; with `--ask` and no URL, the
  selector appears with the link in the clipboard, or an empty field to type
  or paste one.
- `--tray` keeps running until the icon is hidden or turned off in the
  preferences; it is what the session runs at login.
- When a rule matches, GTK is not even initialised, so links open instantly
  and it also works without a graphical session (for example over SSH).
- Exit status: `0` on success, `1` if a link could not be opened, `2` for
  invalid options.

Examples:

```sh
gnome-browser-selector --list
gnome-browser-selector --dry-run https://valenciaj.example/panel
gnome-browser-selector -b "google-chrome/Profile 1" -w https://calendar.google.com
gnome-browser-selector --ask https://github.com    # ask even if a rule matches
```

# Integration with other programs

- **GNOME and most applications** (`xdg-open`, `gio open`, links in chats and
  e-mails) use the default browser, so they go through the selector once it is
  the default.
- **Programs that use `$BROWSER`** (`git web--browse`, `python -m webbrowser`,
  `gh`…): add this to `~/.profile`:

  ```sh
  export BROWSER="$HOME/.local/bin/gnome-browser-selector"
  ```

- **`sensible-browser` / `x-www-browser`** (Debian, Ubuntu):
  `make install-alternatives` registers it as a system alternative (requires
  sudo).
- **Without a graphical session**: rules and `--browser` work; if the selector
  were needed, an error is shown instead.

# Configuration file

Everything can be configured from the preferences, but the settings are a plain
TOML file, `~/.config/gnome-browser-selector/config.toml`
(`gnome-browser-selector --config-path` prints it; the
`GNOME_BROWSER_SELECTOR_CONFIG` environment variable points to another file).
A commented example is available in `data/config.example.toml`.

```toml
[general]
strip_tracking = false        # always remove tracking parameters
remember_by_default = false   # tick "Remember this choice" by default

[[entries]]                   # rename, hide or reorder detected entries
id = "google-chrome/Profile 1"
label = "Work"

[[entries]]
id = "firefox/default"
hidden = true

[[instances]]                 # custom entries
id = "chrome-sandbox"
label = "Chrome (sandbox)"
browser = "google-chrome"
data_dir = "~/.local/share/gnome-browser-selector/instances/sandbox"
# profile = "Profile 1"       # instead of data_dir: an existing profile
# args = ["--disable-extensions"]

[[rules]]
kind = "prefix"               # "domain" (default), "prefix" or "regex"
pattern = "github.com/valenciaj"
entry = "google-chrome/Profile 2"
# private = true
# open_in = "window"          # "default", "tab" or "window"
# enabled = false
# name = "Personal GitHub"
```

- Entries listed in `[[entries]]` are shown first, in that order.
- Unknown keys are errors, to catch typos. If the file has errors, the command
  line uses the default configuration (with a warning) and the preferences
  refuse to edit it, so that it is never overwritten.
- When saving from the preferences, the comments at the top of the file and in
  `[general]` are kept; comments inside entries, instances and rules are not.

# Language

The program follows the desktop language (`LANGUAGE`, `LC_ALL`,
`LC_MESSAGES`, `LANG`). It is available in English (default) and Spanish. To
run it in a specific language:

```sh
LANGUAGE=en gnome-browser-selector --help
```

Translations are gettext catalogues in the `po/` directory of the project.

# Troubleshooting

**A link opens in the wrong place.** Run
`gnome-browser-selector --dry-run <URL>` to see which rule matched, or use
*Test a URL* in the preferences. Remember that the first matching rule wins.

**The selector does not appear at all.** Check that it is the default browser
(*Preferences → General*, or `xdg-settings get default-web-browser`).

**The top bar icon does not appear.** In GNOME it needs the AppIndicator
extension: check that it is enabled in the *Extensions* application (in Ubuntu,
*Ubuntu AppIndicators*; elsewhere, install *AppIndicator and KStatusNotifierItem
Support*). Check also *Preferences → General → Top Bar*, and run
`gnome-browser-selector --tray` in a terminal to see any error.

**A browser is missing from the list.** It needs a launcher (`.desktop` file)
that accepts URLs: either registered for `x-scheme-handler/https`, or in the
*WebBrowser* category with `%u`/`%U` in its `Exec` line.

**The browser window does not come to the front.** On Wayland the window
manager decides; the program passes on the activation token it receives, but
some applications don't provide one.

**"The configuration file has errors".** Open it (*Preferences → General →
Open*), fix the line shown in the message, and reopen the preferences.

**Isolated instances of Flatpak browsers** need a data directory the sandbox
can access.

# Limitations

- Choosing a **specific window** that is already open is not possible from a
  regular application on Wayland; you can choose between the browser's default
  behaviour, a new tab and a new window.
- The program **cannot know which application opened a link**, so rules can
  only look at the URL.
- GNOME decides where the selector window appears; Wayland does not allow
  placing it next to the mouse pointer.

# License

MIT © 2026 Javier Valencia. Source code:
<https://github.com/valenciaj/gnome-browser-selector>
