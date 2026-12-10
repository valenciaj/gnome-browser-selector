# gnome-browser-selector

*[Read in English](README.md)*

Selector de navegador para GNOME. Se registra como navegador predeterminado y,
cada vez que se abre un enlace, decide con qué **navegador, perfil o instancia**
abrirlo: automáticamente, según tus reglas, o preguntando con una pequeña
ventana cuando ninguna regla coincide.

Escrito en Rust con GTK 4 y libadwaita. Disponible en inglés y en español.

<p align="center">
  <img src="docs/screenshots/es/selector.png" alt="El selector" width="420">
</p>

**Manual de usuario:** [en línea](docs/manual/manual.es.md) ·
[PDF](docs/manual/gnome-browser-selector-manual.es.pdf)

## Características

- Detecta los navegadores instalados (paquetes del sistema, Flatpak y Snap) y
  sus **perfiles**: Chrome, Chromium, Brave, Edge, Vivaldi y Opera a partir de
  `Local State`; Firefox, LibreWolf, Waterfox, Floorp y Zen a partir de
  `profiles.ini`. También detecta lanzadores hechos a mano, como «Brave (Tor)».
- **Instancias propias**: un navegador con su propio directorio de datos
  aislado, o un perfil o navegador con argumentos extra.
- **Reglas** por dominio (con comodines), por prefijo de URL (por ejemplo, un
  usuario u organización de GitHub) o por expresión regular, con modo privado y
  pestaña o ventana nueva.
- **Icono en la barra superior** para abrir un enlace que escribas o que
  acabes de copiar (lo toma del portapapeles), o las preferencias.
- Ventana de selección: URL editable con limpieza de parámetros de rastreo,
  teclas **1–9**, **Ctrl+C** para copiar el enlace en lugar de abrirlo, **Esc**
  para cancelar y **«Recordar esta elección»** para el dominio o un prefijo de
  la URL.
- **Preferencias** para ordenar (arrastrando o con las flechas), renombrar y
  ocultar entradas, gestionar instancias y reglas, probar qué regla se aplica a
  una URL y fijar o restaurar el navegador predeterminado. La página *Acerca
  de* muestra la versión y los enlaces del proyecto.
- Se puede usar desde la **línea de órdenes**, directamente o a través de
  `xdg-open`, `gio open`, `$BROWSER` y `sensible-browser`. Cuando una regla
  coincide, el enlace se abre al instante (ni siquiera se carga GTK).

## Instalación

Requisitos (Ubuntu/Debian):

```sh
sudo apt install build-essential libgtk-4-dev libadwaita-1-dev
# Rust ≥ 1.88 (https://rustup.rs)
```

Compilar, instalar en `~/.local`, registrarlo como navegador predeterminado y
mostrar su icono en la barra superior:

```sh
make install
make install-desktop-shortcut   # opcional: acceso directo en el escritorio
```

El navegador predeterminado anterior se guarda; `make uninstall` lo restaura.
En GNOME el icono de la barra superior necesita la extensión AppIndicator
(activada por defecto en Ubuntu).

Otros objetivos: `make test`, `make check` (tests, rustfmt y clippy),
`make manual` (manuales en PDF, requiere pandoc y XeLaTeX), `make screenshots`,
`make set-default`, `make unset-default`, `make install-alternatives`.

## Uso

Al pulsar un enlace en cualquier aplicación aparece el selector (o se aplica
una regla). Para abrir tú un enlace, cópialo y elige **Abrir un enlace…** en el
icono de la barra superior: el selector aparece con el enlace copiado ya
puesto.

| Tecla | Acción |
|---|---|
| `1` … `9` | Abrir con esa entrada |
| Flechas + `Intro` | Moverse y abrir |
| `Ctrl+C` | Copiar el enlace y cerrar |
| `Ctrl+L` | Ir al campo del enlace |
| `Esc` | Cancelar (o pasar al siguiente enlace) |
| `Alt+P` / `Alt+N` / `Alt+R` / `Alt+A` | Privado / ventana nueva / recordar / aplicar a |
| `Ctrl+,` | Preferencias |

### Preferencias

| General | Navegadores | Reglas |
|---|---|---|
| ![General](docs/screenshots/es/prefs-general.png) | ![Navegadores](docs/screenshots/es/prefs-browsers.png) | ![Reglas](docs/screenshots/es/prefs-rules.png) |

### Línea de órdenes

```text
gnome-browser-selector [OPTIONS] [URL]...

  -a, --ask            Mostrar siempre el selector, ignorando las reglas
  -b, --browser <ID>   Abrir directamente con esta entrada (ver --list)
  -p, --private        Abrir en modo privado / incógnito
  -w, --new-window     Abrir en una ventana nueva
  -t, --new-tab        Abrir en una pestaña nueva
  -n, --dry-run        Mostrar qué se haría sin abrir nada
  -l, --list           Listar los navegadores, perfiles e instancias disponibles
      --set-default    Registrar el selector como navegador predeterminado
      --unset-default  Restaurar el navegador predeterminado anterior
      --config-path    Mostrar la ruta del fichero de configuración
      --preferences    Abrir la ventana de preferencias
      --tray           Mostrar el icono en la barra superior
```

Sin URL se abren las preferencias; `--ask` sin URL muestra el selector con el
enlace del portapapeles, o con el campo vacío para escribir uno.

## Reglas

Las reglas se evalúan **de arriba abajo** y **gana la primera que coincide**;
si ninguna coincide, se muestra el selector.

```toml
[[rules]]
kind = "prefix"                    # "domain" (por defecto), "prefix" o "regex"
pattern = "github.com/valenciaj"
entry = "google-chrome/Profile 2"  # id de --list
private = false                    # opcional
open_in = "default"                # opcional: "default", "tab" o "window"
```

| Tipo | Patrón | Coincide | No coincide |
|---|---|---|---|
| `domain` | `*.valenciaj.example` | `valenciaj.example`, `www.valenciaj.example` | `notvalenciaj.example` |
| `domain` | `dev-*.foo.com` | `dev-api.foo.com` | `prod-api.foo.com` |
| `prefix` | `github.com/valenciaj` | `github.com/valenciaj/dotfiles` | `github.com/valenciaj-labs` |
| `prefix` | `github.com/valen*` | `github.com/valenciaj-labs` | `github.com/other` |
| `regex` | `^https://github\.com/valenciaj-labs/` | `https://github.com/valenciaj-labs/x` | `https://github.com/valenciaj/x` |

- **domain** compara solo el host; un `*.` al principio significa «el dominio y
  sus subdominios», y cualquier otro `*` no sale de una etiqueta.
- **prefix** compara el comienzo de la URL sin distinguir mayúsculas, para
  `http` y `https` salvo que indiques el esquema, y respeta los segmentos de la
  ruta; un `*` final lo convierte en prefijo literal.
- **regex** se aplica a la URL completa, sin distinguir mayúsculas.

Pruébalas con `gnome-browser-selector --dry-run URL` o con *Probar una URL* en
las preferencias. El [manual](docs/manual/manual.es.md#reglas) las explica en
detalle.

## Configuración

`~/.config/gnome-browser-selector/config.toml`: todo se puede editar desde las
preferencias o a mano. Hay un ejemplo comentado en
[`data/config.example.es.toml`](data/config.example.es.toml).

## Traducciones

La interfaz sigue el idioma del escritorio (`LANGUAGE`, `LC_ALL`,
`LC_MESSAGES`, `LANG`). Los mensajes se escriben en inglés en el código y se
traducen en catálogos gettext en [`po/`](po/); un test comprueba que todos los
mensajes tienen traducción.

## Limitaciones

- Elegir una ventana concreta ya abierta no es posible en Wayland; se puede
  elegir pestaña o ventana nueva.
- No se sabe qué aplicación abrió el enlace, así que las reglas solo ven la URL.
- GNOME decide dónde aparece la ventana del selector.

## Licencia

[MIT](LICENSE) © 2026 Javier Valencia
