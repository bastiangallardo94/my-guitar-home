# My Guitar Home

App de escritorio **cross-OS (Linux · macOS · Windows)** para buscar y aprender tabs de **guitarra, bajo y batería**, reproducir la canción, **quitar la guitarra** para tocar encima y conectar tu guitarra a una **cadena de efectos digitales propia** que suene junto con la música.

> **Estado: Fase 2 en curso (diciembre 2026).** Hay una app de escritorio funcional (Tauri 2 + React + Rust) con biblioteca local, práctica con alphaTab y synth nativo, motor de audio nativo con pedalboard DSP y temas, biblioteca de 20 amplis NAM con sus IRs, afinador, separación de stems y CI multiplataforma. El prototipo HTML y la documentación de diseño siguen disponibles para validar la interfaz.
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
- **Práctica:** render de la tablatura con alphaTab 1.9, selector de pista, pausa/stop, bucle, barra de progreso con búsqueda de posición y **velocidad 0.5×–1.25×**. El cursor de reproducción es visible (barra de compás + línea de beat + notas activas resaltadas), la vista sigue la línea activa al estilo Songsterr (`ScrollMode.OffScreen`, sin saltos si desplazas a mano), el transporte muestra el **compás y tiempo actuales**, se puede hacer **doble clic en un beat para reproducir desde ahí** y `,`/`.` saltan ±1 compás. Herramientas integradas en el transporte: **bucle A–B** (marcar A y B en la posición actual, marcadores en la barra, repetir automático al superar B y botón Limpiar), **metrónomo** con clic acentuado por compás programado con WebAudio sobre el reloj del transporte, **count-in** de un compás antes de empezar (cancelable), **speed trainer** (sube la velocidad cada 5/10/20/30/60 s en pasos de 0.05× o 0.10× hasta un objetivo) y **estadísticas de práctica** (tiempo activo, sesiones, velocidad máxima y última práctica en SQLite, visibles en la cabecera de Práctica y en las tarjetas de Biblioteca). Preferencias persistidas en `mgh.practiceTools.v1`. Fuente **Tab (MIDI)**: alphaTab exporta el MIDI de la pista seleccionada y **RustySynth + el SoundFont Sonivox lo sintetizan en Rust** a un WAV temporal cacheado; suena por el motor nativo con el mismo transporte, seek, bucle y time-stretch que los stems (si la síntesis nativa fallara, cae al synth WebAudio de alphaTab). Fuente **Stems**: el audio separado suena desde el motor nativo con el cursor de alphaTab sincronizado (media externa) y **time-stretch sin cambio de tono con Signalsmith Stretch**. Incluye **modal de pedalboard rápido** (preset, tema, bypass y parámetros sin salir de Práctica, compartido con Guitarra).
- **Audio de la canción y separación de stems:** vincula MP3/FLAC/WAV/OGG/M4A (se copia el original y se normaliza a WAV estéreo 44.1 kHz con `ffmpeg`), elige modelo (**Equilibrado · `htdemucs_6s`** de 6 pistas o **Rápido · `htdemucs`** de 4), separa en segundo plano con progreso y cancelación, y mezcla los stems en la práctica: M/S por pista, volumen, modos **Sin guitarra / Solo guitarra / Todo**, persistencia por canción, borrar stems o quitar audio. Los stems se cargan en el motor nativo y suenan mezclados con tu guitarra a través del pedalboard.
- **Vídeo de YouTube (opcional):** en Práctica se pega un enlace o ID de YouTube y se carga en un iframe con la IFrame Player API (sin descargar ni extraer audio). Con «Usar vídeo como fuente» el transporte de alphaTab controla el vídeo (play/pausa, seek, bucle, A–B, count-in y metrónomo) y el cursor sigue la posición del vídeo mediante el handler de media externa; la velocidad usa el reproductor de YouTube. La URL se recuerda por canción y el reproductor se destruye al salir.
- **Exportar backing:** desde el panel de stems se exporta la mezcla actual (aplica M/S/volumen y la lógica de solo, igual que el motor) a **WAV** (directo, PCM 16 bits estéreo), **FLAC** o **MP3 192 kbps** (codificados con `ffmpeg`), con diálogo nativo de guardado (`tauri-plugin-dialog`), nombre propuesto «Canción - backing.ext» y confirmación con ruta y tamaño.
- **Motor nativo de canción y synth del tab:** reproductor de audio (WAV PCM 16 bits mapeados con **mmap** cuando son PCM16 estándar, sin copia heap; remuestreo lineal a la frecuencia de salida), transporte con play/pausa/seek, cambio de velocidad en vivo entre 0.5× y 1.5× (a 1× interpolación directa; en otro caso, **Signalsmith Stretch** con compensación de latencia y pre-roll acotado, banco creado solo al usar velocidad ≠ 1× y pistas silenciadas omitidas del STFT), mezcla estéreo + guitarra mono con la cadena FX procesada **por bloques** (`FxChain::process_block`), controles por atómicos y comandos por ring SPSC sin locks en el callback. El synth del tab usa **RustySynth** (MIT) y cachea cada pista en `synth/<song_id>/track-<n>.wav` con LRU de 256 MB. En desarrollo solo se optimizan `mgh-audio`, `mgh-dsp`, `mgh-core` y Signalsmith Stretch; `release` usa `lto = "thin"`, `codegen-units = 1` y `strip = true`.
- **Buscar:** coincidencias locales + catálogo público de Songsterr (`/api/search`) con filtros de instrumento/dificultad y botón «Ver en Songsterr» que abre la ficha en el navegador. Con **Songsterr Plus**, la app no automatiza la descarga (su política solo permite el botón Download del reproductor web): descarga manualmente Guitar Pro o MusicXML desde Songsterr y pulsa **«Importar última descarga»** en Biblioteca para leer el archivo más reciente de `~/Downloads`; se guarda en tu SQLite local y no se duplica si lo reimportas (deduplicación por SHA-256). También existe su MCP oficial con OAuth, pero no expone descarga/exportación de archivos.
- **Guitarra — motor de audio nativo (CPAL):** captura la entrada (p. ej. Scarlett 2i2), la pasa por la cadena de efectos DSP en tiempo real y la mezcla a la salida elegida; ganancias de entrada/salida, medidores y **selector de canal de entrada** (Canal 1/2/… con medidores por canal) para interfaces multifunción. Incluye tarjeta **Diagnóstico de conexión** (dispositivos, frecuencias, estado del motor, señal en vivo y tono de prueba de 440 Hz). Probado en duplex con la Scarlett 2i2 4th Gen.
- **Pedalboard:** 20 efectos DSP propios en Rust: `gate`, `comp`, `drive`, `distortion`, `eq`, `chorus`, `delay` (con filtro de tono en la repetición), `reverb`, `amp`, `cab`, `fuzz`, `bitcrush`, `nam`, `ir` y los pedales de inspiración circuital **Tube Screamer** (`ts`), **Big Muff** (`muff`), **RAT** (`rat`), **Phaser**, **Flanger** y **Trémolo**, con sobremuestreo 2×, recorte asimétrico, acoplamientos, stacks de tono y DC blocker (ver [`docs/11-pedales-dsp.md`](docs/11-pedales-dsp.md)). 12 presets de fábrica (Clean, Crunch (Mi rig), Lead, Ambient, Riff Crudo, **Blues Screamer**, **Muro de Fuzz**, **RAT de Metal**, **Swirl Psych**, **Trémolo Surf**, Arcade 8-bit, Crudo B/N), bypass, parámetros en tiempo real sin locks, reordenar con ← → o **arrastrando la agarradera ⠿** (con indicador antes/después), añadir/quitar pedales y persistencia local del rig.
- **Presets de usuario y asignación a canciones:** modal **Presets…** para guardar el rig actual con nombre propio, renombrar, duplicar y eliminar (los de fábrica no se modifican; se guardan en `localStorage` `mgh.presets.v1`), disponibles también en el modal rápido y en el desplegable de preset. Desde Guitarra se puede **asignar el preset activo a la canción actual** (`mgh.songRig.v1`); al abrir esa canción en Práctica se aplica su rig, la Biblioteca muestra el chip «Rig: …» y el modal rápido parte de ese preset.
- **NAM e IR reales + biblioteca de 20 amplis:** efecto **Amp NAM** con [nam-rs](https://github.com/OpenSauce/nam-rs) (WaveNet, LSTM, Linear, Sequential, Slimmable; inferencia pura Rust en tiempo real, remuestreo lineal si el modelo usa otra frecuencia, metadatos de autor/cab) y efecto **Cabinet IR** con convolución FIR directa sobre WAV de respuesta de impulso (PCM 16/24/32 o float, mono, normalizado y recortado a 2048 taps). Incluye una **biblioteca abierta de 20 amplis icónicos en NAM con sus 5 IRs de gabinete emparejados** (`public/amps/`, ~8,6 MB, descargada con `scripts/fetch_amp_library.py` desde `NAM_models` GPL-3.0 y `ToneTinkerer` MIT/CC0; créditos en `public/amps/CREDITS.md`): botón **«Amplis (20)»** en Guitarra que abre un buscador/filtro por carácter y carga el par NAM + IR en la cadena, además de la carga manual de archivos desde el inspector. Los modelos se guardan en `<app_data_dir>/fx/<node_id>/` y se cargan de forma perezosa cuando la cadena activa los referencia; el runtime NAM precalentado se reutiliza entre reconstrucciones de la cadena y los modelos de nodos eliminados se limpian automáticamente.
- **Temas de pedales:** **Garaje 91**, **Chip 8** (sprites 8×8 originales generados con `design/tools/generate_pixel_pedal_art.py`, tipografía Silkscreen) y **Fotocopia**; cambiar tema no altera la cadena, filtra el catálogo de efectos firma (Fuzz en Garaje 91, Bitcrusher en Chip 8) y los presets temáticos activan su tema. Sin modo oscuro global todavía.
- **Afinador:** análisis YIN nativo en un hilo aparte sobre la señal cruda de entrada (35 Hz–1.2 kHz, guitarra y bajo), con nota, octava, cents, frecuencia y aguja en la vista Guitarra.
- **Empaquetado del worker:** `src-tauri/tauri.conf.json` incluye el script/requisitos del worker y el SoundFont (`resources/soundfont/sonivox.sf2`) como recursos; `resolve_worker_config` usa el repo en desarrollo y los recursos del paquete en producción (con modelos en `app_data_dir/models` si no existe `worker/models`). El SoundFont no se duplica en el frontend: se sirve bajo demanda como blob para el fallback WebAudio de alphaTab. Ajustes muestra estado del worker, ruta de Python, carpeta de modelos, modelos descargados y su licencia. `worker/setup.sh` autodetecta GPU NVIDIA y elige ruedas PyTorch CUDA o CPU (`MGH_WORKER_DEVICE=cpu|cuda` para forzarlo). El `setup.sh` y la guía están en `worker/README.md`.
- **CI multiplataforma:** `.github/workflows/ci.yml` ejecuta build del frontend, `cargo fmt --check`, tests Rust y compilación `tauri build --debug --no-bundle` en Ubuntu, macOS y Windows.
- **Empaquetado e instaladores:** `tauri.conf.json` con metadatos de bundle (publisher, homepage, copyright, licencia GPL-3.0-or-later, iconos `.ico`/`.icns`, recursos del worker y SoundFont, recomendación de `ffmpeg` en `.deb`, WebView2 bootstrapper en Windows). `.github/workflows/release.yml` (manual o tags `v*`) construye instaladores **Linux** (`.deb`, `.rpm`, `.AppImage`), **macOS** (`app`, `.dmg`) y **Windows** (`nsis`, `msi`), los sube como artefactos y, en tags `v*`, crea un GitHub Release en borrador con todos los instaladores. Por defecto son builds **alpha sin firmar**; el firmado/notarización de macOS se activa definiendo los secretos `APPLE_*` (el firmado de Windows requiere certificado propio).
- **Accesibilidad:** enlace «Saltar al contenido», foco enfocable en `main`, modales con foco atrapado + Escape + restauración del foco al elemento que los abrió, `aria-valuetext` y teclado completo (flechas, Home/End, PageUp/PageDown) en la barra de progreso, región de estado oculta para anunciar transporte, roles/etiquetas en controles y regiones en vivo para toast y estadísticas, contraste AA corregido en los tres temas y respeto a `prefers-reduced-motion`. Auditoría axe-core WCAG 2.1 A/AA: **0 violaciones** en todas las vistas, modales y temas (ver [`docs/09-accesibilidad.md`](docs/09-accesibilidad.md)).
- **Recursos y rendimiento:** liberación de stems/synth del motor al salir de Práctica o cambiar de fuente (`unload_player`), limpieza de caché `synth/` al borrar canciones y de staging huérfano, `Drop` del orquestador que mata el worker hijo al cerrar, polling de Práctica/Tab a 45 ms solo reproduciendo (300 ms en pausa) y afinador activado solo en la vista Guitarra con buffers reutilizados y decimación ×2; medidores y afinador fusionados en un único IPC `audio_meters`. Los comandos pesados (ffmpeg, lectura de stems/modelos, síntesis, borrados, almacenamiento) corren con `spawn_blocking`, las tabs viajan como cuerpo binario IPC, SQLite usa una conexión persistente WAL con `list_songs` sin N+1 y el cliente HTTP del catálogo se reutiliza. El frontend carga vistas y alphaTab bajo demanda, difiere escrituras de `localStorage` 120 ms y recorta assets públicos (solo Bravura `.otf`/`.woff2`, sin `.sf3`). La exportación de backing mezcla por bloques y Ajustes muestra el uso de disco con botón para vaciar la caché de synth.
- **Práctica a pantalla completa (Modo Enfoque) y atajos:** botón **Pantalla completa** y tecla `F` abren la práctica a pantalla completa nativa (con fallback Web Fullscreen) ocultando el cromo de la app; la tab ocupa toda la ventana con clústeres flotantes de canción/pista, zoom/vista/salir, dock de transporte/bucle A–B/velocidad y botones flotantes siempre visibles para **Pedalboard** (modal centrado), **Herramientas**, **Mezcla**, **Fuente** y **Atajos** (un panel a la vez, `Esc` por capas). Incluye asas A/B arrastrables en la barra de progreso, botones de velocidad `−`/`+`, zoom persistido (`mgh.practiceView.v1`), botones flotantes rediseñados con iconos SVG propios y estética «Garaje 91» (papel, tinta, sombra dura, cinta) y atajos estilo Songsterr: `Espacio`, `F`, `L`, `[`/`]`, `Backspace`, `←`/`→`, `,`/`.` (±1 compás), `Shift+←/→`, `S`, `+`/`−`, `N`, `C`, `M`/`Alt+M`, `T`, `?`/`F1`, más doble clic en un beat para reproducir desde ahí. Sin editor de tablatura ni revisiones (fuera de alcance).
- **Ajustes e i18n (es/en):** dispositivos detectados, estado del worker, modelos de stems con su licencia, uso de almacenamiento, versión y créditos, y selector de **idioma de la interfaz** (Español / English, persistido en `mgh.lang.v1`, actualiza `<html lang>`). Toda la UI (navegación, biblioteca, práctica, guitarra, modales, temas, errores de interfaz y textos de efectos/parámetros) está traducida; los mensajes de error del backend Rust permanecen en español.
- **Limitaciones actuales:** la exportación de backing requiere stems separados (no exporta el synth de la tab ni la guitarra en vivo); FLAC/MP3 necesitan `ffmpeg`; el cursor se alinea de forma lineal con la duración del audio/tab (sin puntos de sincronía finos); los stems estándar se mapean con mmap (la primera lectura de páginas puede venir de disco si el sistema las descargó) y los WAV con chunks no estándar se decodifican en memoria; el worker Python requiere `uv`/`ffmpeg` y su venv no se incluye en el instalador (los scripts sí; el venv se prepara con `setup.sh`, ~1–2 GB con PyTorch CPU o ~6 GB con CUDA); el worker es de un solo uso (~3–4 s de arranque por separación) para no retener RAM/VRAM en reposo; los modelos de stems se descargan la primera vez, no hay botón de descarga aparte; NAM remuestrea con interpolación lineal y el IR usa FIR directo (coste O(taps) por muestra, hasta 2048); la velocidad de stems/tab nativo añade latencia de STFT compensada en la línea de tiempo, no en el monitoreo de guitarra; no hay empaquetado firmado; los temas de pedales son claros y no hay modo oscuro global.
- **Pendientes conocidos:** pasada manual con lector de pantalla real (Orca/NVDA/VoiceOver) y sustituir el sidecar Python por un worker nativo.

### Cómo ejecutar en desarrollo

Requisitos: Node 20+, Rust (instalado con `rustup` en `~/.cargo`), `ffmpeg` y, para separar stems, `uv` + Python (probado con 3.14). En Linux hacen falta las librerías WebKitGTK 4.1 / GTK3 / ALSA (ya presentes en Omarchy). Para la separación de stems instala una vez el worker:

```bash
cd worker && ./setup.sh && cd ..   # crea worker/.venv (PyTorch CPU sin GPU; ~6 GB si hay CUDA)
```

```bash
source "$HOME/.cargo/env"    # añade esto a tu ~/.bashrc si abres una terminal nueva
npm install
npm run tauri dev            # desarrollo con recarga en caliente (ocupa la terminal)
npm run app                  # compila el binario standalone y lo abre liberando la terminal
npm run app:fast             # abre el último binario compilado sin recompilar
npm run app:install          # además crea un acceso directo en el lanzador de apps (Linux)
# otras comprobaciones
npm run build                # typecheck + build del frontend
cargo test -p mgh-core -p mgh-audio -p mgh-dsp   # biblioteca, synth, stem, motor, afinador, DSP (NAM/IR)
MGH_RUN_WORKER_TEST=1 cargo test -p mgh-core worker_separates_synthetic_audio -- --nocapture  # worker real (lento)
cargo run -p mgh-audio --example devices        # lista dispositivos de audio (CPAL)
cargo run -p mgh-audio --example engine_smoke   # prueba silenciosa del motor (entrada→FX→salida)
cargo run -p mgh-audio --example engine_stems_smoke -- /ruta/a/stems   # prueba silenciosa del reproductor de stems
cargo run -p mgh-core --example synth_smoke -- /ruta/archivo.mid /tmp/out.wav   # render nativo MIDI + SoundFont
cargo build -p my-guitar-home
```

Estructura: `src/` (UI React + alphaTab + estilos), `src-tauri/` (shell Tauri, comandos IPC), `crates/core` (SQLite, importación, catálogo Songsterr, orquestador de stems, synth nativo MIDI→WAV), `crates/dsp` (efectos, cadena, NAM e IR en tiempo real), `crates/audio-engine` (CPAL, motor entrada→FX→salida, reproductor de stems/audio, afinador), `worker/` (sidecar Python de separación y su venv/modelos locales, fuera de git), `fixtures/` (tab original de prueba en MusicXML y modelo NAM lineal de prueba), `public/amps/` (20 modelos NAM + 5 IRs + manifiesto y créditos). El arte SVG de los pedales está en `public/img/pedals/`, los sprites Chip 8 en `public/img/pedals/bit8/` y el SoundFont compartido en `resources/soundfont/`. Detalles del worker en [`worker/README.md`](worker/README.md).

Flujo de stems: añade el audio en **Práctica → Canción y stems → Añadir audio**, pulsa **Separar pistas** (se descarga el modelo la primera vez), espera el progreso y elige **Sin guitarra** para tocar encima; tu guitarra entra por la interfaz y el pedalboard de **Guitarra** mientras los stems suenan por el motor nativo. La fuente **Stems** inicia el motor automáticamente si estaba detenido (usando los dispositivos y ganancias guardados en Guitarra).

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
| [`docs/09-accesibilidad.md`](docs/09-accesibilidad.md) | Auditoría axe-core, correcciones de contraste/foco/teclado y limitaciones |
| [`docs/10-practica-enfoque.md`](docs/10-practica-enfoque.md) | Propuesta de diseño (pendiente de validar): controles estilo Songsterr, atajos y Modo Enfoque a pantalla completa con botones/paneles flotantes |
| [`docs/11-pedales-dsp.md`](docs/11-pedales-dsp.md) | Investigación de modelado de pedales (circuito vs. caja negra vs. caja gris) y catálogo DSP implementado |
| [`docs/12-reproductor-songsterr.md`](docs/12-reproductor-songsterr.md) | Revisión de Songsterr, cursor visible, auto-scroll, compás/tiempo, doble clic en beat y siguientes ideas |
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
