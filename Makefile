# Instalación local (por defecto en ~/.local, sin sudo).
#   make install      compila, instala y lo pone como navegador predeterminado
#   make uninstall    restaura el navegador anterior y borra los ficheros

PREFIX  ?= $(HOME)/.local
BINDIR  ?= $(PREFIX)/bin
DATADIR ?= $(PREFIX)/share
CARGO   ?= cargo

APP_ID  := es.valenciaj.BrowserSelector
BIN     := gnome-browser-selector
DESKTOP := $(DATADIR)/applications/$(APP_ID).desktop
ICON    := $(DATADIR)/icons/hicolor/scalable/apps/$(APP_ID).svg
ICONDIR := $(DATADIR)/icons/hicolor

.PHONY: all build test check install install-files set-default unset-default \
        uninstall install-alternatives uninstall-alternatives clean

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
	@echo "Para programas que usan \$$BROWSER, añade a ~/.profile:"
	@echo "    export BROWSER=$(BINDIR)/$(BIN)"

unset-default:
	-$(BINDIR)/$(BIN) --unset-default

uninstall: unset-default
	rm -f $(DESTDIR)$(BINDIR)/$(BIN) $(DESTDIR)$(DESKTOP) $(DESTDIR)$(ICON)
	-update-desktop-database -q $(DESTDIR)$(DATADIR)/applications
	@echo "La configuración (~/.config/$(BIN)) se conserva."

# Opcional (requiere sudo): usarlo también para sensible-browser / x-www-browser.
install-alternatives:
	sudo update-alternatives --install /usr/bin/x-www-browser x-www-browser $(BINDIR)/$(BIN) 210
	sudo update-alternatives --set x-www-browser $(BINDIR)/$(BIN)

uninstall-alternatives:
	sudo update-alternatives --remove x-www-browser $(BINDIR)/$(BIN)

clean:
	$(CARGO) clean
