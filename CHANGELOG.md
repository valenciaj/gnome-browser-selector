# Changelog

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/);
el proyecto sigue [Semantic Versioning](https://semver.org/lang/es/).

## [0.4.0] - 2026-12-02

### Añadido

- «Recordar» en el selector puede crear una regla de prefijo: la nueva fila
  «Aplicar a» (`Alt+A`) ofrece el dominio o la URL hasta el primer o el segundo
  segmento de la ruta (`github.com/voiper/…`).

## [0.3.0] - 2026-12-02

### Añadido

- Reglas por prefijo de URL (`kind = "prefix"`), más sencillas que una
  expresión regular para enrutar rutas concretas, como usuarios u
  organizaciones de GitHub. Respetan los segmentos de la ruta
  (`github.com/voiper` no coincide con `github.com/voiper-labs`); un `*` final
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

[0.4.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/valenciaj/gnome-browser-selector/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/valenciaj/gnome-browser-selector/releases/tag/v0.1.0
