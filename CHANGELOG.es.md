# Registro de cambios

*[Read in English](CHANGELOG.md)*

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/);
el proyecto sigue [Semantic Versioning](https://semver.org/lang/es/).

## [0.8.0] - 2026-12-10

### Añadido

- Página *Acerca de* en las preferencias: icono, nombre, desarrollador, versión
  (al pulsarla se copia) y descripción; enlaces al sitio web, para informar de
  un problema, a las notas de la versión y al manual de usuario; el ID de la
  aplicación, las versiones de GTK y libadwaita en uso y la licencia.
- El menú del icono de la barra superior termina con la versión instalada (no
  se puede pulsar).

### Cambiado

- La ventana de preferencias es algo más ancha, para que quepan los nombres de
  las cuatro páginas.

## [0.7.0] - 2026-12-10

### Añadido

- Los navegadores, perfiles y reglas se pueden reordenar en las preferencias
  arrastrando una fila por el asa de su izquierda y soltándola encima o debajo
  de otra. Una línea indica dónde caerá, y la página se desplaza al arrastrar
  cerca de su borde superior o inferior. Las flechas siguen funcionando.

### Corregido

- Las descripciones emergentes de los botones de subir, bajar y eliminar
  salían en español en la interfaz en inglés.

## [0.6.0] - 2026-12-04

### Añadido

- Icono en la barra superior (en GNOME, mediante la extensión AppIndicator) con
  **Abrir un enlace…**, **Preferencias** y **Ocultar el icono**; el doble clic
  o el clic central también abren un enlace. Se inicia con la sesión y se
  activa o desactiva en *Preferencias → General → Barra superior*.
  `make install` lo activa; `--tray` lo ejecuta.
- El selector abierto sin enlace (desde el icono, desde *Abrir un enlace…* del
  lanzador o con `--ask`) se rellena con el enlace que haya en el portapapeles:
  una URL, un host como `github.com/valenciaj` o el primer enlace
  `http(s)://` de un texto copiado.
- `Ctrl+L` en el selector lleva al campo del enlace.
- Icono simbólico de la aplicación.

## [0.5.0] - 2026-12-02

### Añadido

- La aplicación está traducida: inglés por defecto y español, según el idioma
  del escritorio (`LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG`). Las
  traducciones son catálogos gettext en `po/`, incluidos en el binario.
- Documentación bilingüe: `README.md` y `CHANGELOG.md` en inglés, con copias
  `.es.md` en español, y configuración de ejemplo en los dos idiomas.
- Manual de usuario en inglés y en español, en Markdown y en PDF
  (`docs/manual/`), con capturas de pantalla; `make manual` lo genera.
- Capturas reproducibles con datos de demostración (`make screenshots`).
- `make install-desktop-shortcut`: acceso directo en el escritorio.

### Cambiado

- La ruta del fichero de configuración se muestra abreviada con `~/`.

### Corregido

- Una sesión con `GDK_BACKEND` o `BROADWAY_DISPLAY` cuenta como sesión
  gráfica.
- Las comillas alrededor del patrón de una regla se traducen («…» en español).

## [0.4.0] - 2026-12-02

### Añadido

- «Recordar» en el selector puede crear una regla de prefijo: la nueva fila
  «Aplicar a» (`Alt+A`) ofrece el dominio o la URL hasta el primer o el segundo
  segmento de la ruta (`github.com/valenciaj/…`).

## [0.3.0] - 2026-12-02

### Añadido

- Reglas por prefijo de URL (`kind = "prefix"`), más sencillas que una
  expresión regular para enrutar rutas concretas, como usuarios u
  organizaciones de GitHub. Respetan los segmentos de la ruta
  (`github.com/valenciaj` no coincide con `github.com/valenciaj-labs`); un `*` final
  las convierte en prefijo literal.

## [0.2.1] - 2026-12-02

### Corregido

- `--set-default` y `--unset-default` (y por tanto `make install` y
  `make uninstall`) abrían las preferencias en lugar de cambiar el navegador
  predeterminado.
- Se detectan los lanzadores de navegador que no declaran `MimeType` pero
  aceptan URL, como un `.desktop` propio de «Brave (Tor)» con `--tor`.

## [0.2.0] - 2026-12-02

### Añadido

- Ventana de preferencias (`--preferences`, botón ⚙ o `Ctrl+,` en el
  selector):
  - Navegador predeterminado del sistema: usar el selector o restaurar el
    anterior.
  - Opciones del selector y acceso al fichero de configuración.
  - Entradas: ordenar, renombrar y ocultar.
  - Instancias propias: crear, editar y eliminar (con deshacer).
  - Reglas: crear, editar, reordenar, activar y eliminar, con validación en
    vivo, ayuda de sintaxis y prueba de URL.
- Acciones del lanzador: «Abrir un enlace…» y «Preferencias».

### Cambiado

- Sin URL se abren las preferencias; el selector vacío pasa a `--ask`.
- Guardar la configuración conserva los comentarios de cabecera y de
  `[general]`.

## [0.1.0] - 2026-12-02

### Añadido

- Detección de navegadores (sistema, Flatpak, Snap) y de sus perfiles:
  Chromium y derivados vía `Local State`, Firefox y derivados vía
  `profiles.ini`.
- Instancias propias con directorio de datos aislado, perfil o argumentos
  extra.
- Reglas por dominio (con comodines) y por expresión regular; gana la primera
  que coincide.
- Ventana de selección con URL editable, limpieza de parámetros de rastreo,
  atajos 1–9, Ctrl+C para copiar, Esc para cancelar, modo privado, ventana
  nueva y «Recordar para este dominio».
- CLI: `--ask`, `--browser`, `--private`, `--new-window`, `--new-tab`,
  `--dry-run`, `--list`, `--set-default`, `--unset-default` y `--config-path`.
- Configuración TOML en `~/.config/gnome-browser-selector/config.toml`.
- `Makefile` para instalar en `~/.local` y registrar el navegador
  predeterminado.

[0.8.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/valenciaj/gnome-browser-selector/releases/tag/v0.1.0
