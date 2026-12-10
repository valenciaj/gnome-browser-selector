*[Read in English](manual.en.md) · [PDF](gnome-browser-selector-manual.es.pdf)*

# Introducción

**gnome-browser-selector** se registra como navegador predeterminado de GNOME.
Cada vez que se abre un enlace —desde un chat, un correo, una terminal o
cualquier otra aplicación— decide con qué **navegador, perfil o instancia** se
abre:

- automáticamente, siguiendo tus **reglas** (por ejemplo, todo lo que cuelga
  de `github.com/valenciaj` va al perfil «Código abierto» de Chrome), o
- mostrando una pequeña ventana de **selección** cuando ninguna regla coincide.

Está escrito en Rust con GTK 4 y libadwaita, está disponible en inglés y en
español, y se puede usar tanto desde el escritorio como desde la línea de
órdenes.

![El selector, que aparece cuando ninguna regla coincide con el enlace](../screenshots/es/selector.png)

# Instalación

## Requisitos

- GNOME (Wayland o X11). Otros escritorios funcionan si siguen los estándares
  de freedesktop.org para aplicaciones predeterminadas.
- Para compilarlo: Rust 1.88 o posterior (<https://rustup.rs>), GTK 4.14 o
  posterior y libadwaita 1.5 o posterior, con sus ficheros de desarrollo.

En Ubuntu o Debian:

```sh
sudo apt install build-essential libgtk-4-dev libadwaita-1-dev
```

## Instalar

Desde el directorio del proyecto:

```sh
make install
```

Compila el programa, lo instala en `~/.local` (sin necesidad de root), lo
pone como **navegador predeterminado** y muestra su [icono en la barra
superior](#icono-de-la-barra-superior). El navegador que lo era hasta ese
momento se guarda para poder restaurarlo después.

Para tener además un acceso directo en el escritorio:

```sh
make install-desktop-shortcut
```

## Desinstalar

```sh
make uninstall
```

Se restaura el navegador predeterminado anterior y se borran los ficheros
instalados y el icono de la barra superior. Tu configuración (`~/.config/gnome-browser-selector`) se conserva.

# Primeros pasos

1. Instálalo con `make install`.
2. Pulsa cualquier enlace en otra aplicación: aparece el selector.
3. Pulsa el número del navegador que quieras, o haz clic en él.
4. Marca **Recordar esta elección** cuando un sitio deba abrirse siempre en el
   mismo sitio: la próxima vez se abrirá directamente, sin preguntar.
5. Para abrir tú un enlace, cópialo y elige **Abrir un enlace…** en el icono de
   la barra superior.

Ejecuta `gnome-browser-selector --list` para ver los navegadores y perfiles
detectados, y abre las preferencias (desde el menú de aplicaciones o con
`gnome-browser-selector --preferences`) para renombrarlos, reordenarlos u
ocultarlos.

# El selector

El selector muestra el enlace, la lista de navegadores y perfiles, y algunas
opciones.

![El selector](../screenshots/es/selector.png)

- **Enlace**: la URL que se va a abrir. Se puede editar antes de elegir. Si
  tiene parámetros de rastreo (`utm_*`, `fbclid`, `gclid`…), un botón junto a
  ella los quita. Cuando el selector se abre sin enlace (desde el icono de la
  barra superior o con `--ask`), se rellena con el enlace del portapapeles: el
  campo indica entonces *Enlace (del portapapeles)*.
- **Lista de navegadores**: cada fila es un navegador, un perfil o una
  instancia propia. Las nueve primeras tienen un número: púlsalo para abrir el
  enlace ahí.
- **Modo privado / incógnito**: abre el enlace en una ventana privada.
- **Abrir en ventana nueva**: en lugar de en una pestaña nueva de una ventana
  existente.
- **Recordar esta elección**: crea además una regla, para que la próxima vez
  el enlace se abra directamente (ver más abajo).
- **Aplicar a**: qué abarca la regla que se recuerda (todo el dominio o solo
  parte de la ruta).

El botón del engranaje de la barra superior abre las preferencias, y el botón
de copiar copia el enlace al portapapeles en lugar de abrirlo.

## Teclado

| Tecla | Acción |
|---|---|
| `1` … `9` | Abrir con esa entrada |
| Flechas, `Intro` | Moverse por la lista y abrir |
| `Ctrl+C` | Copiar el enlace y cerrar |
| `Esc` | Cancelar (o pasar al siguiente enlace si hay varios) |
| `Alt+P` | Activar o desactivar el modo privado |
| `Alt+N` | Activar o desactivar la ventana nueva |
| `Alt+R` | Activar o desactivar «Recordar esta elección» |
| `Alt+A` | Elegir a qué se aplica la regla recordada |
| `Intro` en el campo del enlace | Ir a la lista de navegadores |
| `Ctrl+L` | Ir al campo del enlace |
| `Ctrl+,` | Abrir las preferencias |

Si se abren varios enlaces a la vez, el selector los muestra uno detrás de
otro («1 de 3» en el título).

## Recordar esta elección

Con **Recordar esta elección** marcado, al abrir el enlace se añade también una
regla al **final** de la lista de reglas, con el navegador y las opciones
elegidas (modo privado, ventana nueva). Va al final porque, si el selector ha
aparecido, ninguna regla anterior coincidía, así que no puede pisar a ninguna.

Si el enlace tiene ruta, **Aplicar a** permite elegir el alcance de la regla.
Para `https://github.com/valenciaj/gnome-browser-selector/pulls`:

| Opción | Regla que se crea |
|-----|-----|
| Todo github.com (por defecto) | dominio `github.com` |
| github.com/valenciaj/… | prefijo `github.com/valenciaj` |
| github.com/valenciaj/gnome-browser-selector/… | prefijo `github.com/valenciaj/gnome-browser-selector` |

Las reglas se pueden editar después en las preferencias.

# Icono de la barra superior

Un icono en la barra superior permite abrir un enlace sin esperar a que lo abra
otra aplicación: uno que escribas o uno que acabes de copiar.

- **Clic izquierdo** muestra su menú:
  - **Abrir un enlace…** abre el selector. Si en el portapapeles hay un enlace
    (una URL, un host como `github.com/valenciaj` o un texto con un enlace
    `https://…` dentro), aparece ya rellenado y con la lista de navegadores
    seleccionada, de modo que `1`…`9` lo abren al momento. Si no, escribe o
    pega el enlace.
  - **Preferencias** abre las preferencias.
  - **Ocultar el icono** quita el icono, también en las próximas sesiones. Se
    vuelve a activar en *Preferencias → General → Barra superior*.
  - La última línea muestra la versión instalada; no se puede pulsar.
- **Doble clic** o **clic central**: lo mismo que *Abrir un enlace…*.

![El selector abierto desde el icono de la barra superior, con el enlace copiado](../screenshots/es/selector-clipboard.png)

`make install` lo activa y, desde entonces, se inicia con cada sesión. En GNOME
el icono lo muestra la extensión *AppIndicator* (*Ubuntu AppIndicators* en
Ubuntu, activada por defecto). GNOME desactiva las extensiones mientras la
pantalla está bloqueada; el icono vuelve solo al desbloquearla.

*Abrir un enlace…* está también en el menú del lanzador (clic derecho en el
icono de la aplicación en el dock o en la cuadrícula de aplicaciones), y
`gnome-browser-selector --ask` hace lo mismo desde una terminal.

# Reglas

Las reglas deciden, sin preguntar, dónde se abre un enlace.

- Se evalúan **en orden, de arriba abajo**, y gana la **primera** que
  coincide.
- Las reglas desactivadas se saltan.
- Una regla cuyo navegador o perfil de destino ya no existe se ignora (con un
  aviso) y se sigue con la siguiente.
- Si ninguna coincide, se muestra el selector.

Cada regla tiene un **tipo**, un **patrón**, un **destino** (un navegador,
perfil o instancia) y, opcionalmente, **modo privado** y **abrir en**
(pestaña o ventana).

Hay tres tipos de reglas.

## Dominio

Compara solo el **host** del enlace: no tiene en cuenta el esquema, el puerto,
la ruta ni la query. No distingue mayúsculas, y los dominios internacionales se
comparan en su forma normalizada (punycode).

| Patrón | Coincide | No coincide |
|-----|------|-----|
| `valenciaj.example` | `valenciaj.example` | `www.valenciaj.example` |
| `*.valenciaj.example` | `valenciaj.example`, `www.valenciaj.example`, `a.b.valenciaj.example` | `notvalenciaj.example` |
| `*.google.*` | `docs.google.com`, `google.es` | `google.evil.com.xx` |
| `mail.*.com` | `mail.foo.com` | `mail.foo.bar.com` |
| `dev-*.foo.com` | `dev-api.foo.com` | `prod-api.foo.com` |
| `*` | cualquier host | — |

- Un `*.` **al principio** significa «este dominio y cualquier subdominio».
- Cualquier otro `*` es un comodín **dentro de una sola parte** del nombre:
  nunca cruza un punto.
- Si pegas una URL completa como patrón, solo se usa su host.

## Prefijo de URL

Compara el **comienzo del enlace**. Es la forma más sencilla de dirigir rutas
concretas, como usuarios u organizaciones de GitHub:

| Patrón | Coincide | No coincide |
|-----|------|-----|
| `github.com/valenciaj` | `github.com/valenciaj`, `github.com/valenciaj/dotfiles`, `github.com/valenciaj?tab=stars` | `github.com/valenciaj-labs`, `gist.github.com/valenciaj` |
| `github.com/valenciaj/` | `github.com/valenciaj/dotfiles` | `github.com/valenciaj` |
| `github.com/valen*` | `github.com/valenciaj`, `github.com/valenciaj-labs` | `github.com/other` |
| `https://gitlab.com/grupo` | `https://gitlab.com/grupo/x` | `http://gitlab.com/grupo/x` |
| `github.com` | todo `github.com` | `github.com.evil.com`, `gist.github.com` |

- **Sin esquema** (`github.com/…`) vale para `http://` y `https://`; **con
  esquema**, solo para ese.
- **No distingue mayúsculas**, y el dominio se normaliza igual que en las
  reglas de dominio.
- **Respeta los segmentos de la ruta**: el prefijo tiene que acabar donde acaba
  un segmento del enlace, así que `github.com/valenciaj` no captura
  `github.com/valenciaj-labs`.
- Un `*` **al final** lo convierte en un prefijo literal, que puede cortar a
  mitad de segmento. Un `*` en cualquier otra posición es un error.

## Expresión regular

Una expresión regular (sintaxis del crate `regex` de Rust,
<https://docs.rs/regex/latest/regex/#syntax>) que se aplica al **enlace
completo**. No distingue mayúsculas, salvo que empiece por `(?-i)`.

```text
^https://github\.com/valenciaj-labs/
^https://docs\.example\.org/(private|internal)/
```

Úsala solo cuando no baste con un dominio o un prefijo.

## Probar las reglas

La página **Reglas** de las preferencias tiene un campo **Probar una URL** que
indica qué regla se aplicaría a un enlace y cómo se abriría. Desde la línea de
órdenes, `--dry-run` muestra lo mismo sin abrir nada:

```text
$ gnome-browser-selector --dry-run https://github.com/valenciaj/dotfiles
URL:      https://github.com/valenciaj/dotfiles
Regla:    #1 prefix "github.com/valenciaj" → google-chrome/Profile 2
Entrada:  google-chrome/Profile 2 (Código abierto)
Orden:    /usr/bin/google-chrome-stable '--profile-directory=Profile 2' https://github.com/valenciaj/dotfiles
```

# Preferencias

La ventana de preferencias se abre con el botón del engranaje del selector
(`Ctrl+,`), desde el menú de aplicaciones o el lanzador, o con
`gnome-browser-selector --preferences`. Cada cambio se guarda al momento.

## General

![Página General](../screenshots/es/prefs-general.png)

- **Navegador predeterminado**: muestra el navegador web predeterminado del
  sistema. *Usar el selector* convierte este programa en el predeterminado;
  cuando ya lo es, *Restaurar el anterior* devuelve el papel al navegador que
  tenías antes.
- **Quitar siempre los parámetros de rastreo**: `utm_*`, `fbclid`, `gclid` y
  similares se eliminan antes de aplicar las reglas y abrir.
- **Marcar «Recordar esta elección» por defecto** en el selector.
- **Barra superior**: muestra u oculta el [icono de la barra
  superior](#icono-de-la-barra-superior), ahora y al iniciar sesión.
- **Fichero de configuración**: dónde se guardan los ajustes, con un botón para
  abrirlo en un editor de texto.

## Navegadores

![Página Navegadores](../screenshots/es/prefs-browsers.png)

**Navegadores y perfiles** muestra todas las entradas del selector:

- el interruptor la muestra u oculta en el selector (las ocultas pueden seguir
  usándose en reglas),
- el orden se cambia arrastrando una fila por el asa de su izquierda (⠿) y
  soltándola encima o debajo de otra, o con las flechas,
- al pulsar una fila se le cambia el nombre (*Original* recupera el nombre
  detectado),
- *Restablecer* recupera el orden, los nombres y la visibilidad originales.

Las **instancias propias** son entradas que creas tú (ver *Navegadores,
perfiles e instancias*).

![Edición de una instancia propia](../screenshots/es/instance-dialog.png)

## Reglas

![Página Reglas](../screenshots/es/prefs-rules.png)

- **Probar una URL** indica qué regla se aplicaría a un enlace.
- Las reglas se reordenan arrastrando una fila por su asa o con las flechas,
  se activan o desactivan con el interruptor y se editan pulsando la fila. Un
  icono de aviso marca las reglas con un patrón no válido o cuyo destino ya no
  existe.
- Al eliminar una regla o una instancia, se puede deshacer desde la
  notificación que aparece.

![Edición de una regla](../screenshots/es/rule-dialog.png)

El editor de reglas comprueba el patrón mientras escribes, explica la sintaxis
del tipo elegido y tiene su propio campo de prueba.

## Acerca de

![Página Acerca de](../screenshots/es/prefs-about.png)

El nombre de la aplicación, su desarrollador, la versión y la descripción. Al
pulsar la versión se copia, por ejemplo para incluirla al informar de un
problema. Debajo hay enlaces al sitio web, para informar de un problema, a las
notas de la versión y a este manual (se abren en el navegador), y el ID de la
aplicación, las versiones de GTK y libadwaita en uso y la licencia.

# Navegadores, perfiles e instancias

## Detección

El programa busca las aplicaciones registradas para abrir enlaces web
(`x-scheme-handler/http` y `https`), y también los lanzadores de la categoría
*WebBrowser* que aceptan una URL (`%u` o `%U` en su línea `Exec`). Así se
cubren los navegadores instalados como paquetes del sistema, Flatpak y Snap, y
los lanzadores hechos a mano, como uno de «Brave (Tor)» que ejecute
`brave-browser --tor %U`.

Los duplicados se unifican (por ejemplo, `google-chrome.desktop` y su alias
oculto `com.google.Chrome.desktop`). Los accesos directos de aplicaciones web
(`chrome --app-id=…`) no son navegadores y se descartan.

En los navegadores conocidos se leen también los **perfiles**:

- Navegadores basados en Chromium (Chrome, Chromium, Brave, Edge, Vivaldi,
  Opera), de su fichero `Local State`.
- Navegadores basados en Firefox (Firefox, LibreWolf, Waterfox, Floorp, Zen),
  de `profiles.ini`.

Un navegador con un solo perfil aparece como una única entrada; con varios
perfiles, hay una entrada por perfil. Tu navegador habitual sale primero y el
resto por orden alfabético, salvo que los reordenes.

## Identificadores de entrada

Las reglas y la línea de órdenes se refieren a las entradas por su
identificador (`gnome-browser-selector --list` los muestra todos):

| Tipo | Formato | Ejemplo |
|-------|------|-----|
| Navegador sin perfiles (o con uno) | id del fichero .desktop | `brave-browser` |
| Perfil de Chromium | `<navegador>/<carpeta del perfil>` | `google-chrome/Profile 1` |
| Perfil de Firefox | `<navegador>/<nombre del perfil>` | `firefox/default-release` |
| Instancia propia | el id que le des | `chrome-sandbox` |

El id de un navegador (`google-chrome`) también vale como destino aunque tenga
perfiles: abre el navegador sin indicar perfil.

## Instancias propias

Una instancia propia es una entrada más en el selector. Hay tres tipos:

- **Datos aislados**: el navegador se ejecuta con su propio directorio de
  datos, así que no comparte sesión, cookies ni extensiones con el resto
  (`--user-data-dir` en navegadores Chromium, `--profile` en Firefox). Útil para
  la banca, para pruebas o para cuentas de clientes. El directorio se crea la
  primera vez que se usa.
- **Perfil existente con argumentos**: un perfil detectado más argumentos
  extra de línea de órdenes.
- **Navegador con argumentos**: cualquier navegador con argumentos extra, por
  ejemplo `--tor` o `--disable-extensions`.

## Modo privado, pestañas y ventanas

| | Navegadores Chromium | Navegadores Firefox |
|---|---|---|
| Privado | `--incognito` (`--inprivate` en Edge) | `--private-window` |
| Ventana nueva | `--new-window` | `--new-window` |
| Pestaña nueva | comportamiento por defecto | `--new-tab` |

Los navegadores que el programa no conoce abren el enlace de forma normal; con
ellos no está disponible el modo privado.

# Línea de órdenes

```text
gnome-browser-selector [OPTIONS] [URL]...
```

| Opción | Descripción |
|---|---|
| `-a`, `--ask` | Mostrar siempre el selector, ignorando las reglas |
| `-b`, `--browser <ID>` | Abrir directamente con esta entrada, sin reglas ni selector |
| `-p`, `--private` | Abrir en modo privado / incógnito |
| `-w`, `--new-window` | Abrir en una ventana nueva |
| `-t`, `--new-tab` | Abrir en una pestaña nueva |
| `-n`, `--dry-run` | Mostrar qué se haría sin abrir nada |
| `-l`, `--list` | Listar los navegadores, perfiles e instancias disponibles |
| `--set-default` | Registrar el selector como navegador predeterminado |
| `--unset-default` | Restaurar el navegador predeterminado anterior |
| `--config-path` | Mostrar la ruta del fichero de configuración |
| `--preferences` | Abrir la ventana de preferencias |
| `--tray` | Mostrar el icono en la barra superior (sustituye al que esté en marcha) |
| `-h`, `--help` / `-V`, `--version` | Ayuda y versión |

- Las URL pueden ser completas (`https://…`), dominios sueltos (`example.com`,
  que se abre con `https://`; `localhost`, con `http://`) o ficheros locales
  (`./index.html`).
- Con varias URL, cada una sigue su propio camino (regla o selector).
- Sin URL se abren las preferencias; con `--ask` y sin URL, aparece el selector
  con el enlace del portapapeles, o con el campo vacío para escribir o pegar
  uno.
- `--tray` sigue en marcha hasta que se oculta el icono o se desactiva en las
  preferencias; es lo que ejecuta la sesión al iniciarse.
- Cuando una regla coincide ni siquiera se inicializa GTK, así que los enlaces
  se abren al instante, y funciona también sin sesión gráfica (por ejemplo, por
  SSH).
- Código de salida: `0` si todo va bien, `1` si algún enlace no se pudo abrir,
  `2` si las opciones no son válidas.

Ejemplos:

```sh
gnome-browser-selector --list
gnome-browser-selector --dry-run https://valenciaj.example/panel
gnome-browser-selector -b "google-chrome/Profile 1" -w https://calendar.google.com
gnome-browser-selector --ask https://github.com    # pregunta aunque haya regla
```

# Integración con otros programas

- **GNOME y la mayoría de aplicaciones** (`xdg-open`, `gio open`, enlaces en
  chats y correos) usan el navegador predeterminado, así que pasan por el
  selector en cuanto lo es.
- **Programas que usan `$BROWSER`** (`git web--browse`, `python -m webbrowser`,
  `gh`…): añade esto a `~/.profile`:

  ```sh
  export BROWSER="$HOME/.local/bin/gnome-browser-selector"
  ```

- **`sensible-browser` / `x-www-browser`** (Debian, Ubuntu):
  `make install-alternatives` lo registra como alternativa del sistema
  (requiere sudo).
- **Sin sesión gráfica**: las reglas y `--browser` funcionan; si hiciera falta
  el selector, se muestra un error.

# Fichero de configuración

Todo se puede configurar desde las preferencias, pero los ajustes son un
fichero TOML normal, `~/.config/gnome-browser-selector/config.toml`
(`gnome-browser-selector --config-path` lo muestra; la variable de entorno
`GNOME_BROWSER_SELECTOR_CONFIG` apunta a otro fichero). Hay un ejemplo
comentado en `data/config.example.es.toml`.

```toml
[general]
strip_tracking = false        # quitar siempre los parámetros de rastreo
remember_by_default = false   # marcar «Recordar esta elección» por defecto

[[entries]]                   # renombrar, ocultar o reordenar entradas
id = "google-chrome/Profile 1"
label = "Trabajo"

[[entries]]
id = "firefox/default"
hidden = true

[[instances]]                 # entradas propias
id = "chrome-sandbox"
label = "Chrome (aislado)"
browser = "google-chrome"
data_dir = "~/.local/share/gnome-browser-selector/instances/sandbox"
# profile = "Profile 1"       # en lugar de data_dir: un perfil existente
# args = ["--disable-extensions"]

[[rules]]
kind = "prefix"               # "domain" (por defecto), "prefix" o "regex"
pattern = "github.com/valenciaj"
entry = "google-chrome/Profile 2"
# private = true
# open_in = "window"          # "default", "tab" o "window"
# enabled = false
# name = "GitHub personal"
```

- Las entradas de `[[entries]]` se muestran primero, en ese orden.
- Las claves desconocidas son errores, para detectar erratas. Si el fichero
  tiene errores, la línea de órdenes usa la configuración por defecto (con un
  aviso) y las preferencias no permiten editarlo, para no sobrescribirlo nunca.
- Al guardar desde las preferencias se conservan los comentarios del principio
  del fichero y los de `[general]`; los de dentro de entradas, instancias y
  reglas, no.

# Idioma

El programa sigue el idioma del escritorio (`LANGUAGE`, `LC_ALL`,
`LC_MESSAGES`, `LANG`). Está disponible en inglés (por defecto) y en español.
Para usarlo en un idioma concreto:

```sh
LANGUAGE=en gnome-browser-selector --help
```

Las traducciones son catálogos gettext en el directorio `po/` del proyecto.

# Solución de problemas

**Un enlace se abre donde no debe.** Ejecuta
`gnome-browser-selector --dry-run <URL>` para ver qué regla coincidió, o usa
*Probar una URL* en las preferencias. Recuerda que gana la primera regla que
coincide.

**El selector no aparece nunca.** Comprueba que es el navegador predeterminado
(*Preferencias → General*, o `xdg-settings get default-web-browser`).

**El icono de la barra superior no aparece.** En GNOME necesita la extensión
AppIndicator: comprueba que está activada en la aplicación *Extensiones* (en
Ubuntu, *Ubuntu AppIndicators*; en otras distribuciones, instala *AppIndicator
and KStatusNotifierItem Support*). Revisa también *Preferencias → General →
Barra superior* y ejecuta `gnome-browser-selector --tray` en una terminal para
ver si da algún error.

**Falta un navegador en la lista.** Necesita un lanzador (fichero `.desktop`)
que acepte URL: registrado para `x-scheme-handler/https`, o de la categoría
*WebBrowser* con `%u`/`%U` en su línea `Exec`.

**La ventana del navegador no pasa al frente.** En Wayland lo decide el gestor
de ventanas; el programa transmite el token de activación que recibe, pero
algunas aplicaciones no lo proporcionan.

**«El fichero de configuración tiene errores».** Ábrelo (*Preferencias →
General → Abrir*), corrige la línea que indica el mensaje y vuelve a abrir las
preferencias.

**Las instancias aisladas de navegadores Flatpak** necesitan un directorio de
datos al que el sandbox tenga acceso.

# Limitaciones

- Elegir una **ventana concreta** ya abierta no es posible desde una aplicación
  normal en Wayland; se puede elegir entre lo que haga el navegador, una pestaña
  nueva o una ventana nueva.
- El programa **no puede saber qué aplicación abrió un enlace**, así que las
  reglas solo pueden mirar la URL.
- GNOME decide dónde aparece la ventana del selector; Wayland no permite
  colocarla junto al puntero.

# Licencia

MIT © 2026 Javier Valencia. Código fuente:
<https://github.com/valenciaj/gnome-browser-selector>
