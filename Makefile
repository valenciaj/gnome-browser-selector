# Local installation (in ~/.local by default, no sudo needed).
#   make install      build, install and make it the default web browser
#   make uninstall    restore the previous browser and remove the files
#   make manual       build the PDF manuals (needs pandoc and xelatex)

PREFIX  ?= $(HOME)/.local
BINDIR  ?= $(PREFIX)/bin
DATADIR ?= $(PREFIX)/share
CARGO   ?= cargo

APP_ID  := es.valenciaj.BrowserSelector
BIN     := gnome-browser-selector
DESKTOP := $(DATADIR)/applications/$(APP_ID).desktop
ICON    := $(DATADIR)/icons/hicolor/scalable/apps/$(APP_ID).svg
ICONDIR := $(DATADIR)/icons/hicolor
DESKTOP_DIR := $(shell xdg-user-dir DESKTOP 2>/dev/null || echo $(HOME)/Desktop)
VERSION := $(shell sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
MANUALS := docs/manual/gnome-browser-selector-manual.en.pdf docs/manual/gnome-browser-selector-manual.es.pdf

.PHONY: all build test check install install-files set-default unset-default \
        uninstall install-alternatives uninstall-alternatives \
        install-desktop-shortcut uninstall-desktop-shortcut manual screenshots clean

all: build

build:
	$(CARGO) build --release --locked

test:
	$(CARGO) test --locked

check: test
	$(CARGO) fmt --check
	$(CARGO) clippy --all-targets --locked -- -D warnings

install: build install-files
ifeq ($(DESTDIR),)
	@$(MAKE) --no-print-directory set-default
endif

install-files:
	install -Dm755 target/release/$(BIN) $(DESTDIR)$(BINDIR)/$(BIN)
	install -d $(DESTDIR)$(DATADIR)/applications
	sed 's|@BINDIR@|$(BINDIR)|g' data/$(APP_ID).desktop.in > $(DESTDIR)$(DESKTOP)
	install -Dm644 data/icons/$(APP_ID).svg $(DESTDIR)$(ICON)
	-update-desktop-database -q $(DESTDIR)$(DATADIR)/applications
	@if [ -f $(DESTDIR)$(ICONDIR)/icon-theme.cache ]; then \
		gtk-update-icon-cache -q -t -f $(DESTDIR)$(ICONDIR) || true; fi

set-default:
	$(BINDIR)/$(BIN) --set-default
	@echo
	@echo "For programs that use \$$BROWSER, add to ~/.profile:"
	@echo "    export BROWSER=$(BINDIR)/$(BIN)"

unset-default:
	-$(BINDIR)/$(BIN) --unset-default

uninstall: unset-default uninstall-desktop-shortcut
	rm -f $(DESTDIR)$(BINDIR)/$(BIN) $(DESTDIR)$(DESKTOP) $(DESTDIR)$(ICON)
	-update-desktop-database -q $(DESTDIR)$(DATADIR)/applications
	@echo "The configuration (~/.config/$(BIN)) is kept."

# Launcher on the desktop (shown by the desktop icons extension).
install-desktop-shortcut:
	install -Dm755 $(DESKTOP) "$(DESKTOP_DIR)/$(APP_ID).desktop"
	-gio set "$(DESKTOP_DIR)/$(APP_ID).desktop" metadata::trusted true

uninstall-desktop-shortcut:
	rm -f "$(DESKTOP_DIR)/$(APP_ID).desktop"

# Optional (needs sudo): also use it for sensible-browser / x-www-browser.
install-alternatives:
	sudo update-alternatives --install /usr/bin/x-www-browser x-www-browser $(BINDIR)/$(BIN) 210
	sudo update-alternatives --set x-www-browser $(BINDIR)/$(BIN)

uninstall-alternatives:
	sudo update-alternatives --remove x-www-browser $(BINDIR)/$(BIN)

# PDF manuals from docs/manual/manual.{en,es}.md.
manual: $(MANUALS)

docs/manual/gnome-browser-selector-manual.%.pdf: docs/manual/manual.%.md docs/manual/metadata.%.yaml docs/manual/pdf.lua $(wildcard docs/screenshots/*/*.png) Cargo.toml
	cd docs/manual && pandoc manual.$*.md --metadata-file=metadata.$*.yaml \
		-M date="v$(VERSION)" --lua-filter=pdf.lua --pdf-engine=xelatex \
		--resource-path=. -o $(notdir $@)

# Screenshots for the docs, with demo data (needs gtk4-broadwayd, Chrome, ImageMagick).
screenshots:
	scripts/screenshots.sh

clean:
	$(CARGO) clean
