# gnome-browser-selector

Selector de navegador para GNOME. Se registra como navegador predeterminado y,
cada vez que se abre un enlace, decide con qué **navegador, perfil o instancia**
abrirlo: automáticamente según tus reglas o, si ninguna coincide, mostrando una
ventana para elegir.

Escrito en Rust con GTK 4 y libadwaita.

## Características

- Detecta los navegadores instalados (paquetes del sistema, Flatpak y Snap) y
  sus **perfiles**:
  - Chromium y derivados (Chrome, Chromium, Brave, Edge, Vivaldi, Opera), leídos
    de `Local State`.
  - Firefox y derivados (LibreWolf, Waterfox, Floorp, Zen), leídos de
    `profiles.ini`.
- **Instancias aisladas**: un navegador con su propio directorio de datos, que
  no comparte sesión con el resto.
- **Reglas** por dominio (con comodines), por prefijo de URL o por expresión
  regular, con modo privado y pestaña o ventana nueva.
- Ventana de selección:
  - URL editable, con un botón para quitar parámetros de rastreo.
  - Teclas **1–9** para elegir.
  - **Ctrl+C** para copiar el enlace en lugar de abrirlo.
  - **Esc** para cancelar.
  - Opción **«Recordar»** la elección para el dominio o para un prefijo de la
    URL (por ejemplo, `github.com/voiper`).
- **Preferencias**: ordenar, renombrar y ocultar entradas; gestionar instancias
  y reglas; probar qué regla se aplica a una URL; fijar o restaurar el
  navegador predeterminado.
- Usable desde la **línea de comandos**, directa o indirectamente (`xdg-open`,
  `gio open`, `$BROWSER`, `sensible-browser`).
- Cuando una regla coincide no se inicializa GTK, así que el enlace se abre al
  instante.

## Instalación

Requisitos (Ubuntu/Debian):

```sh
sudo apt install build-essential libgtk-4-dev libadwaita-1-dev
# Rust ≥ 1.88 (https://rustup.rs)
```

Compilar, instalar en `~/.local` y registrarlo como navegador predeterminado:

```sh
make install
```

El navegador que estuviera configurado como predeterminado se guarda, y
`make uninstall` lo restaura.

Otros objetivos: `make test`, `make check` (tests, rustfmt y clippy),
`make set-default`, `make unset-default`, `make install-alternatives`.

## Uso

Al pulsar un enlace en cualquier aplicación aparece el selector (o se aplica una
regla). Teclado del selector:

| Tecla | Acción |
|---|---|
| `1`…`9` | Abrir con la entrada correspondiente |
| Flechas + `Intro` | Navegar y abrir |
| `Ctrl+C` | Copiar el enlace y cerrar |
| `Esc` | Cancelar (o pasar al siguiente enlace si hay varios) |
| `Alt+P` / `Alt+N` / `Alt+R` | Privado / ventana nueva / recordar |
| `Alt+A` | Elegir a qué se aplica lo recordado (dominio o prefijo) |
| `Intro` en el campo de URL | Ir a la lista de navegadores |
| `Ctrl+,` | Abrir las preferencias |

### Preferencias

Se abren desde el botón ⚙ del selector, desde el icono de la aplicación (o su
menú contextual) o con `gnome-browser-selector --preferences`. Tiene tres
páginas:

- **General**: navegador predeterminado del sistema (usar el selector o
  restaurar el anterior), limpieza automática de rastreo, «Recordar» marcado
  por defecto y acceso al fichero de configuración.
- **Navegadores**: orden, nombre y visibilidad de cada entrada, e instancias
  propias (datos aislados, perfil con argumentos o navegador con argumentos).
- **Reglas**: lista ordenada con validación en vivo y ayuda de sintaxis. Arriba
  hay un campo **«Probar una URL»** que indica qué regla se aplicaría y con qué
  navegador.

Los cambios se guardan al momento. Se conservan los comentarios de cabecera, los
de `[general]` y el bloque de comentarios encima de cada lista; los comentarios
*dentro* de entradas, instancias o reglas se pierden al guardar desde la
ventana. Si el fichero tiene errores de sintaxis, la ventana no deja editar,
para no sobrescribirlo.

### Línea de comandos

```text
gnome-browser-selector [OPCIONES] [URL]...

  -a, --ask            Mostrar siempre el selector, ignorando las reglas
  -b, --browser <ID>   Abrir directamente con esta entrada (ver --list)
  -p, --private        Modo privado / incógnito
  -w, --new-window     Ventana nueva
  -t, --new-tab        Pestaña nueva
  -n, --dry-run        Mostrar qué se haría sin abrir nada
  -l, --list           Listar navegadores, perfiles e instancias
      --set-default    Registrarlo como navegador predeterminado
      --unset-default  Restaurar el navegador predeterminado anterior
      --config-path    Mostrar la ruta del fichero de configuración
      --preferences    Abrir la ventana de preferencias
```

Sin URL (por ejemplo, al abrirlo desde el menú de aplicaciones) se muestran las
preferencias; con `--ask` y sin URL se muestra el selector con el campo de
enlace vacío, para pegar uno.

Las URL pueden ser completas (`https://…`), dominios sueltos (`example.com`,
que se abre con `https://`) o ficheros locales (`./index.html`). Si se pasan
varias, cada una sigue su propio camino: regla o selector.

Ejemplos:

```sh
gnome-browser-selector --list
gnome-browser-selector --dry-run https://app.voiper.es/panel
gnome-browser-selector -b "google-chrome/Profile 1" -w https://calendar.google.com
gnome-browser-selector --ask https://github.com   # pregunta aunque haya regla
```

**Integración indirecta:**

- **`xdg-open` / `gio open` / aplicaciones de GNOME**: funcionan en cuanto es el
  navegador predeterminado (`make install` o `--set-default`).
- **`$BROWSER`**: lo usan `git web--browse`, `python -m webbrowser`, `gh` y
  otros. Añade a `~/.profile`:

  ```sh
  export BROWSER="$HOME/.local/bin/gnome-browser-selector"
  ```

- **`sensible-browser` / `x-www-browser`** (Debian/Ubuntu): `make
  install-alternatives`. Requiere sudo y afecta a la alternativa del sistema.
- **Sin sesión gráfica** (por ejemplo, por SSH): las reglas y `--browser`
  funcionan; si hiciera falta el selector, se muestra un error.

## Reglas de coincidencia

Las reglas se definen en el fichero de configuración, en `[[rules]]`:

- Se evalúan **en orden, de arriba abajo**, y gana la **primera** que coincide.
- Las desactivadas (`enabled = false`) se saltan.
- Si una regla apunta a una entrada que ya no existe, se ignora con un aviso y
  se sigue con la siguiente.
- Si ninguna coincide, aparece el selector.

```toml
[[rules]]
kind    = "domain"                  # "domain" (por defecto), "prefix" o "regex"
pattern = "*.voiper.es"
entry   = "google-chrome/Profile 1" # id de --list
private = false                     # opcional: modo privado
open_in = "default"                 # opcional: "default", "tab" o "window"
enabled = true                      # opcional
name    = "Trabajo"                 # opcional, descriptivo
```

### `kind = "domain"`

Compara solo el **host** de la URL: no tiene en cuenta el esquema, el puerto,
la ruta ni la query. No distingue mayúsculas, y los dominios internacionales se
comparan en punycode (`ñandú.es` equivale a `xn--and-6ma2c.es`).

| Patrón | Coincide | No coincide |
|---|---|---|
| `voiper.es` | `voiper.es` | `www.voiper.es`, `app.voiper.es` |
| `*.voiper.es` | `voiper.es`, `www.voiper.es`, `a.b.voiper.es` | `notvoiper.es` |
| `*.google.*` | `docs.google.com`, `google.es` | `google.evil.com.xx` |
| `mail.*.com` | `mail.foo.com` | `mail.foo.bar.com` |
| `dev-*.foo.com` | `dev-api.foo.com` | `prod-api.foo.com` |
| `*` | cualquier host | — |

- Un `*.` **al principio** significa «este dominio y cualquier subdominio».
- Cualquier otro `*` es un comodín **dentro de una sola etiqueta**: nunca cruza
  un punto.
- Si pegas una URL completa como patrón (`https://app.voiper.es/x`), se queda
  solo con el host.

### `kind = "prefix"`

Comienzo de la URL. Es la forma más sencilla de afinar por ruta, por ejemplo
para enviar cada usuario u organización de GitHub a un perfil distinto:

```toml
[[rules]]
kind = "prefix"
pattern = "github.com/voiper"
entry = "google-chrome/Profile 1"

[[rules]]
kind = "prefix"
pattern = "github.com/valenciaj"
entry = "google-chrome/Default"
```

- **Sin esquema** (`github.com/…`) vale para `http://` y `https://`. **Con
  esquema** (`https://github.com/…`), solo para ese.
- **No distingue mayúsculas** (`GitHub.com/Voiper` es lo mismo), y el dominio
  se normaliza como en `domain`.
- **Respeta los segmentos de la ruta**: el prefijo tiene que acabar donde acaba
  un segmento de la URL.

| Patrón | Coincide | No coincide |
|---|---|---|
| `github.com/voiper` | `github.com/voiper`, `github.com/voiper/repo`, `github.com/voiper?tab=x` | `github.com/voiper-labs`, `gist.github.com/voiper` |
| `github.com/voiper/` | `github.com/voiper/repo` | `github.com/voiper` |
| `github.com/voi*` | `github.com/voiper`, `github.com/voiper-labs` | `github.com/other` |
| `https://gitlab.com/grupo` | `https://gitlab.com/grupo/x` | `http://gitlab.com/grupo/x` |
| `github.com` | todo `github.com` | `github.com.evil.com`, `gist.github.com` |

Un `*` **al final** convierte el patrón en un prefijo literal, que puede cortar
a mitad de segmento. En cualquier otra posición, `*` no está permitido.

### `kind = "regex"`

Expresión regular (sintaxis del crate
[`regex`](https://docs.rs/regex/latest/regex/#syntax)) aplicada a la **URL
completa**. Por defecto no distingue mayúsculas; usa `(?-i)` para que las
distinga. Sirve para afinar por ruta:

```toml
[[rules]]
kind = "regex"
pattern = '^https://github\.com/voiper/'
entry = "google-chrome/Profile 1"
```

Usa comillas simples en TOML para no tener que escapar las barras invertidas.

### «Recordar» en el selector

Al abrir desde el selector con **«Recordar»** marcado, se añade **al final** de
la lista una regla con las opciones elegidas (privado, ventana nueva). Los
comentarios y el formato del fichero se conservan.

Si la URL tiene ruta, la fila **«Aplicar a»** permite elegir el alcance de la
regla. Por ejemplo, para `https://github.com/voiper/centralita/pulls`:

| Opción | Regla que se crea |
|---|---|
| Todo github.com (por defecto) | `kind = "domain"`, `pattern = "github.com"` |
| github.com/voiper/… | `kind = "prefix"`, `pattern = "github.com/voiper"` |
| github.com/voiper/centralita/… | `kind = "prefix"`, `pattern = "github.com/voiper/centralita"` |

Para que una regla de dominio cubra también los subdominios, edítala y cambia el
patrón por `*.dominio`.

Se añade al final porque, si el selector ha aparecido, ninguna regla anterior
coincidía, así que no pisa a ninguna.

Para saltarte las reglas puntualmente: `gnome-browser-selector --ask URL`.

## Configuración

`~/.config/gnome-browser-selector/config.toml` (ver `--config-path`). Todo se
puede editar desde las preferencias o a mano. Tienes un
ejemplo comentado en [`data/config.example.toml`](data/config.example.toml).
Además de las reglas permite:

- `[general]`: `strip_tracking` (quitar siempre el rastreo) y
  `remember_by_default`.
- `[[entries]]`: renombrar (`label`) u ocultar (`hidden`) entradas detectadas.
  Las que aparecen aquí se muestran primero, en ese orden.
- `[[instances]]`: entradas propias. Pueden tener un directorio de datos aislado
  (`data_dir`), un perfil concreto (`profile`) y argumentos extra (`args`).

### Identificadores de entrada

| Tipo | Formato | Ejemplo |
|---|---|---|
| Navegador sin perfiles (o con uno) | `<id del .desktop>` | `brave-browser` |
| Perfil de Chromium | `<navegador>/<carpeta del perfil>` | `google-chrome/Profile 1` |
| Perfil de Firefox | `<navegador>/<nombre del perfil>` | `firefox/default-release` |
| Instancia propia | el `id` que le des | `chrome-pruebas` |

El id de un navegador (`google-chrome`) también vale como destino aunque tenga
perfiles: abre el navegador sin indicar perfil.

## Limitaciones

- **Elegir una ventana concreta ya abierta** no es posible en Wayland desde una
  aplicación normal. Lo que sí se puede elegir es pestaña (comportamiento por
  defecto) o ventana nueva.
- **No se sabe qué aplicación abrió el enlace**, así que las reglas solo pueden
  mirar la URL.
- La ventana del selector la coloca GNOME; Wayland no permite situarla junto al
  puntero.
- Las instancias aisladas de navegadores Flatpak necesitan que el directorio de
  datos sea accesible desde el sandbox.

## Licencia

[MIT](LICENSE) © 2026 Javier Valencia
