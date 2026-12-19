# My Guitar Home

App de escritorio **cross-OS (Linux · macOS · Windows)** para buscar y aprender tabs de **guitarra, bajo y batería**, reproducir la canción, **quitar la guitarra** para tocar encima y conectar tu guitarra a una **cadena de efectos digitales propia** que suene junto con la música.

> **Estado: fase de planificación (diciembre 2026).** Este repositorio contiene la arquitectura, el stack propuesto, el modelo de datos, el plan de implementación, la investigación técnica, el sistema de temas de pedales y un **prototipo HTML interactivo** para validar el diseño. Todavía no hay código de la aplicación.
>
> **Licencia:** GPL-3.0-or-later (ver [`LICENSE`](LICENSE) y la explicación en [`docs/08-licencias-en-simple.md`](docs/08-licencias-en-simple.md)).

### ▶ Ver el prototipo online: <https://bastiangallardo94.github.io/my-guitar-home/>

También puedes abrirlo localmente: [`design/prototipo.html`](design/prototipo.html) (un solo archivo autocontenido, con datos de ejemplo, sin backend y sin audio real). El sitio de GitHub Pages se despliega automáticamente desde `design/` con el workflow [`.github/workflows/pages.yml`](.github/workflows/pages.yml).

```bash
# Linux
xdg-open design/prototipo.html
# o un servidor local si prefieres
python3 -m http.server 8000 -d design
```

Pantallas enlazables por hash: `#buscar`, `#biblioteca`, `#practica`, `#guitarra`, `#ajustes`.

Prueba estos recorridos:

1. **Buscar** → escribe "luna" o filtra por Batería → «Tengo el archivo…» → añade un tab de ejemplo a la biblioteca.
2. **Biblioteca** → «Practicar» en *Luces de Neón* → cambia entre Guitarra / Bajo / Batería → Play, bucle, velocidad → prueba «Sin guitarra» y la fuente «Tab (MIDI)». La barra superior (sin sidebar) deja casi toda la pantalla para la tablatura.
3. **Práctica → Abrir pedalboard** → se abre el **modal de pedalboard rápido** para activar/desactivar pedales y ajustar parámetros del rig actual sin salir de la práctica; desde ahí, «Abrir pedalboard completo» lleva a la página `Guitarra` para lo complejo (añadir/quitar, arrastrar, reordenar).
4. **Práctica** → abre «Río de Barro» (sin audio) o «Pulso» (con audio, sin stems). Si la fuente quedó en «Tab (MIDI)», cambia a **Stems** → «Añadir audio» → «Separar pistas» → «Sin guitarra».
5. **Guitarra** → prueba los **temas de pedales** (Garaje 91, Chip 8, Fotocopia); edita parámetros, activa/desactiva pedales, **reordena arrastrando desde la agarradera (⠿) o con las flechas ← →**, añade un efecto desde el diálogo (Fuzz en Garaje 91, Bitcrusher en Chip 8) y carga presets temáticos («Riff Crudo», «Arcade 8-bit», «Crudo B/N»).
6. **Ajustes** (engranaje en la barra superior) → buffer/frecuencia y latencia estimada; modelo de stems; tema claro/oscuro; «Borrar caché de stems»; onboarding con el icono de ayuda.
7. Prueba el **modo oscuro**, los estados vacíos, filtros sin resultados y las confirmaciones de borrado.

## Implementación (Fase 1 en curso)

Ya hay una primera rebanada funcional de la app de escritorio (**Tauri 2 + React/TypeScript + Rust**):

- **Biblioteca local:** importa `.gp3–.gp8`, `.gpx`, `.gp`, `.musicxml/.mxl`, `.xml`, `.capx` y `.alphatex`; extrae título, artista y pistas con alphaTab y guarda el archivo + metadatos en SQLite (`<app_data_dir>/library.db` y `tabs/`). Eliminar con confirmación.
- **Práctica:** render de la tablatura con alphaTab 1.9, selector de pista, reproducción con el SoundFont incluido (Sonivox), pausa/stop, velocidad 0.5×–1.25×, bucle y cursor.
- **Buscar:** coincidencias locales + catálogo público de Songsterr (`/api/search`) con filtros de instrumento/dificultad y botón «Ver en Songsterr» que abre la ficha en el navegador.
- **Guitarra — motor de audio nativo (CPAL):** captura la entrada (p. ej. Scarlett 2i2), la pasa por la cadena de efectos DSP en tiempo real y la mezcla a la salida elegida; ganancias de entrada/salida y medidores de entrada y salida. Probado en duplex con la Scarlett 2i2 4th Gen.
- **Pedalboard:** 12 efectos DSP propios en Rust (`gate`, `comp`, `drive`, `distortion`, `eq`, `chorus`, `delay`, `reverb`, `amp`, `cab`, `fuzz`, `bitcrush`), 7 presets (Clean, Crunch (Mi rig), Lead, Ambient, Riff Crudo, Arcade 8-bit, Crudo B/N), bypass, parámetros en tiempo real sin locks, mover con ← →, añadir/quitar pedales y persistencia local del rig.
- **Ajustes:** dispositivos detectados, versión y licencia.
- **Siguiente iteración:** separación de stems (worker Python + `htdemucs_6s`), audio de la canción y mezcla con el motor nativo, transporte/synth propio para la tab, NAM/IR reales, afinador, temas de pedales en la app y empaquetado final.

### Cómo ejecutar en desarrollo

Requisitos: Node 20+, Rust (instalado con `rustup` en `~/.cargo`) y en Linux las librerías WebKitGTK 4.1 / GTK3 / ALSA (ya presentes en Omarchy).

```bash
source "$HOME/.cargo/env"    # añade esto a tu ~/.bashrc si abres una terminal nueva
npm install
npm run tauri dev            # abre la app de escritorio
# otras comprobaciones
npm run build                # typecheck + build del frontend
cargo test -p mgh-core -p mgh-dsp   # pruebas de biblioteca/catálogo y de la cadena DSP
cargo run -p mgh-audio --example devices        # lista dispositivos de audio (CPAL)
cargo run -p mgh-audio --example engine_smoke   # prueba silenciosa del motor (entrada→FX→salida)
cargo build -p my-guitar-home
```

Estructura: `src/` (UI React + alphaTab + estilos), `src-tauri/` (shell Tauri, comandos IPC), `crates/core` (SQLite, importación, catálogo Songsterr), `crates/dsp` (efectos y cadena en tiempo real), `crates/audio-engine` (CPAL, motor entrada→FX→salida), `fixtures/` (tab original de prueba en MusicXML). El arte SVG de los pedales también está copiado en `public/img/pedals/` para la vista Guitarra.

## Documentación

| Documento | Contenido |
| --- | --- |
| [`docs/01-arquitectura.md`](docs/01-arquitectura.md) | Visión, principios, decisión de motor de audio nativo, componentes, flujos, latencia, seguridad, riesgos y ADR |
| [`docs/02-stack-tecnologico.md`](docs/02-stack-tecnologico.md) | Lenguajes, librerías con versiones y licencias, hosts de audio por SO, estructura del repo, CI/CD |
| [`docs/03-flujos-y-ui.md`](docs/03-flujos-y-ui.md) | Sistema de diseño «Grunge 91», navbar superior sin sidebar, pantallas y estados, pedalboard rápido, accesibilidad |
| [`docs/04-modelo-datos-y-almacenamiento.md`](docs/04-modelo-datos-y-almacenamiento.md) | Carpetas locales, esquema SQLite, tipos de dominio, registro de modelos, protocolo del worker e IPC |
| [`docs/05-plan-de-implementacion.md`](docs/05-plan-de-implementacion.md) | Fases, spikes con criterios de éxito, hitos, pruebas, CI/CD, riesgos y Definition of Done |
| [`docs/06-investigacion-fuentes.md`](docs/06-investigacion-fuentes.md) | Hallazgos y enlaces de la investigación (alphaTab, Songsterr, stems, Tauri/Electron, audio nativo, guías web) |
| [`docs/07-temas-de-pedales.md`](docs/07-temas-de-pedales.md) | Temas de pedales (piel + pack funcional), `theme.json`, guía para crear temas, nombres y marcas |
| [`docs/08-licencias-en-simple.md`](docs/08-licencias-en-simple.md) | Licencias explicadas sin jerga y por qué se eligió GPL-3.0-or-later |
| [`design/README.md`](design/README.md) | Guía del prototipo: mapa de pantallas, temas, modal rápido, cómo está construido y qué mirar |

## La propuesta en una tabla

| Aspecto | Decisión |
| --- | --- |
| Shell de escritorio | **Tauri 2** (Rust) + **React 19 + TypeScript + Vite**; compuerta en Fase 0 por WebKitGTK en Linux (plan B: Electron reutilizando UI y motor) |
| Render y modelo de tabs | **alphaTab 1.9** (MPL-2.0): Guitar Pro 3–8, MusicXML/MXL, Capella, alphaTex; tablatura de guitarra, bajo y percusión; cursor y sincronización con medio externo |
| Motor de audio | **Rust + CPAL** en el backend: salida y entrada, transporte por muestras, stems con time-stretch (**Signalsmith Stretch**, MIT), síntesis SoundFont (**OxiSynth/rustysynth**), cadena FX y mezclador |
| Separación de stems | **Sidecar** con protocolo JSON por stdio; Python/PyTorch/ONNX en el MVP, binario nativo ggml/C++ después; modelos descargados bajo demanda con licencia visible (`htdemucs_6s` Equilibrado, BS-RoFormer SW Máxima calidad, Mel-RoFormer Guitar 2 stems) |
| Búsqueda de tabs | Biblioteca local (SQLite FTS5) + importación de archivos + **API pública de búsqueda de Songsterr** solo como catálogo con enlace a su web; sin scraping ni automatización de su reproductor |
| Efectos de guitarra | DSP propio en **Rust** (gate, compresor, overdrive, distorsión, EQ, chorus, delay, reverb, Fuzz, Bitcrusher) + **NAM** puro Rust para amplificadores + **IR** para gabinetes; presets JSON; plugins de terceros recién en Fase 4 |
| Temas de pedales | Paquetes de **piel visual + pack funcional**: **Garaje 91** (Fuzz + preset «Riff Crudo»), **Chip 8** (Bitcrusher + preset «Arcade 8-bit»), **Fotocopia** (preset «Crudo B/N»). Declarativos (JSON + SVG + presets), sin código ejecutable. Cada pedal tiene **ilustración SVG original** (estilo serigrafía zine) en tarjetas, inspector y catálogo |
| Estética de la app | **Grunge crudo**: papel con grano y trama de semitonos, tinta, amarillo, azul piscina, naranja óxido y verde flannel; titulares Anton con sombra desplazada, sellos, cinta adhesiva, contornos de tinta y sombras duras; navbar superior sin sidebar; modo claro y oscuro |
| Almacenamiento | 100 % local: SQLite + archivos (`tabs/`, `audio/`, `stems/`, `models/`, `presets/`, `themes/`) |
| Entorno objetivo inicial | **Linux** (PipeWire/ALSA) + interfaz **Focusrite Scarlett 2i2**; CI y builds para Linux, macOS y Windows |
| Licencia | **GPL-3.0-or-later** (decidida; ver [`LICENSE`](LICENSE)). Habilita ASIO por su licencia GPLv3 y mantiene la app abierta |

## Preguntas para seguir validando el diseño

1. ¿El estilo **más crudo** (fondo con trama de puntos, contornos de tinta en todas las tarjetas, sombra amarilla desplazada en los titulares, cinta adhesiva en el aviso, botones más «recortados») va en la dirección correcta? ¿Aún más crudo o ya suficiente?
2. ¿La **navbar superior sin sidebar** y el mayor espacio para la tab funcionan bien? ¿Falta «Ajustes» como texto visible o basta el engranaje?
3. ¿El **modal de pedalboard rápido** (preset, tema, activar/desactivar pedales, parámetros del pedal seleccionado) cubre lo que querrías hacer sin salir de Práctica? ¿Qué más debería permitir antes de mandarte a la página completa?
4. ¿Los nombres de temas (**Garaje 91**, **Chip 8**, **Fotocopia**) y presets (**Riff Crudo**, **Arcade 8-bit**, **Crudo B/N**) te gustan? ¿Quieres proponer otros?
5. ¿Qué otros temas de pedales te gustaría ver más adelante (válvulas/madera, cassette, synthwave…)?

## Notas

- Todos los nombres de canciones, artistas, tabs y datos del prototipo son ficticios y solo ilustran la interfaz; los tabs y audios de ejemplo son originales/generados.
- Las fuentes de `design/fonts/` son Inter, Fraunces, JetBrains Mono, Anton y Silkscreen (SIL Open Font License).
- Las ilustraciones de los pedales (`design/img/pedals/*.svg`) son arte original generado con `python3 design/tools/generate_pedal_art.py` (GPL-3.0-or-later); se usan como recorte de papel en Garaje 91 y Fotocopia, y como sprites pixelados en Chip 8.
- Las versiones y licencias de librerías citadas corresponden a la investigación de diciembre de 2026 y se re-verifican al iniciar la implementación (ver `docs/06-investigacion-fuentes.md`).
- Licencias: [`docs/08-licencias-en-simple.md`](docs/08-licencias-en-simple.md). Temas de pedales: [`docs/07-temas-de-pedales.md`](docs/07-temas-de-pedales.md).
