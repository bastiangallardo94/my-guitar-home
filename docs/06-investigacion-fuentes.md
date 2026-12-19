# 06 · Investigación técnica y fuentes

> Consultas realizadas el **18 de diciembre de 2026**. Se incluyen fuentes primarias (documentación, repositorios, licencias) y algunas secundarias (comparativas, notas de prensa técnica) que se usan solo como señal para los spikes de la Fase 0.

## 1. Tablaturas: alphaTab

**Hallazgos**

- alphaTab **1.9.0** (2026) es una SDK de notación musical con un mismo núcleo compilado a JavaScript, .NET y Kotlin/Android; licencia **MPL-2.0**.
- Importa **Guitar Pro 3–8** (`.gp3–.gp5`, `.gpx`, `.gp` de GP7/GP8), **MusicXML** (`.musicxml`/`.mxl`), **Capella** (`.capx`) y su formato propio **alphaTex**. Exporta Guitar Pro 7+, alphaTex, **SMF MIDI 1.0** y PCM/WAV.
- Renderiza pentagrama, **tablatura de guitarra**, **tablatura de percusión**, acordes y jianpu; trae cursor, selección, bucle, transposición, control de tempo, mezcla por pista (volumen/pan/solo/mute/transposición) y layout adaptable.
- Incluye sintetizador Web Audio con SoundFont 2/3, pero también **sincronización con audio/video externo** mediante `IExternalMediaHandler` (`playerMode = External Media`): el cursor y las APIs del reproductor siguen una fuente de tiempo externa. Esto es lo que permite usar nuestro transporte nativo como reloj.
- Funciona en navegador/WebView y se puede desplegar con Vite; el prototipo de este repo no usa la librería (solo simula la tablatura), pero la app real sí.

**Implicancias**

- alphaTab cubre el requisito de leer tabs de guitarra, bajo y batería (los dos últimos como pistas con afinación/percusión) sin desarrollar un parser de Guitar Pro.
- Su licencia MPL-2.0 es compatible con un proyecto GPLv3 o propietario si se publican las modificaciones a los propios archivos de alphaTab.
- La reproducción de audio principal (stems + guitarra + efectos) sigue en el motor nativo; alphaTab solo dibuja y sincroniza el cursor. Queda como plan B usar su synth Web Audio si el synth nativo no cumple (ver S5).

**Fuentes**

- alphaTab — Features: <https://alphatab.net/docs/features/>
- alphaTab — Play & sync: <https://alphatab.net/docs/features/play-sync/>
- alphaTab — Audio & Video Sync: <https://alphatab.net/docs/guides/audio-video-sync>
- alphaTab — `IExternalMediaHandler`: <https://alphatab.net/docs/reference/types/synth/iexternalmediahandler>
- alphaTab — repositorio y licencia: <https://github.com/CoderLine/alphaTab> · <https://www.npmjs.com/package/@coderline/alphatab>

## 2. Catálogo de búsqueda: Songsterr

**Hallazgos**

- Songsterr publica una **API de búsqueda de solo lectura** documentada en `https://www.songsterr.com/openapi.json`: `GET /api/search` con parámetros `pattern`, `inst` (`guitar|bass|drums`), `tuning`, `difficulty`, `latest`, `size`, `from`, `explicit`, `more`, `stats`. Devuelve `songId`, artista, título, `tracks` (instrumento, nombre, afinación, dificultad 1–8, vistas), `defaultTrack`, `revisionId` y datos para construir enlaces a la ficha (`/a/wsa/{slug}-tab-s{id}...`).
- La propia API pide un **`User-Agent` que identifique la app y versión** y filtra resultados por país según la IP.
- Su `ai.txt` (actualizado **2026-12-17**) y sus términos indican: la búsqueda y el enlace a la ficha están permitidos; **no** se deben scrapear páginas HTML ni endpoints de datos crudos, ni automatizar funciones de pago (descarga, solo/mute, loop, velocidad, etc.). Existe un servidor MCP oficial con OAuth del usuario para funciones de cuenta/edición, no necesario para nuestro MVP.
- No hay API pública equivalente de Ultimate Guitar; los scrapers de terceros implican riesgo legal y de términos.

**Implicancias**

- El proveedor `SongsterrCatalog` usa únicamente `/api/search` y **enlaza** a la ficha; no descarga tabs crudas ni automatiza el reproductor.
- La práctica dentro de la app se hace con tabs importadas por el usuario o con un catálogo propio futuro con licencias. La UI del prototipo incluye un aviso explícito de esto.
- Si la API cambia, el proveedor está aislado y la biblioteca local sigue siendo el núcleo.

**Fuentes**

- Songsterr — OpenAPI de la API pública: <https://www.songsterr.com/openapi.json>
- Songsterr — política de uso de IA/agentes: <https://songsterr.com/ai.txt>
- Songsterr — Términos de servicio: <https://songsterr.com/terms>

## 3. Separación de stems (quitar la guitarra)

**Hallazgos**

- Modelos de 6 stems (voces, batería, bajo, guitarra, piano, otros) con calidad utilizable en 2026:
  - **Demucs v4 `htdemucs_6s`** (Meta): código MIT; el maintainer aclara en el issue #327 que **los pesos preentrenados no están cubiertos por MIT y son solo para fines científicos**. En proyectos tipo MusicHammer corre en CPU a ~1× la duración de la canción con calidad "aceptable".
  - **BS-RoFormer SW**: mejor calidad de separación de 6 stems; lento en CPU (aprox. 5–10× la duración), mucho más rápido con GPU NVIDIA; **sin licencia declarada** (autor anónimo) y ~739 MB. Existen ports ONNX/GGUF.
  - **Mel-RoFormer Guitar**: separación en 2 stems (guitarra / resto), ~43 MiB, ~2–3× la duración en CPU, calidad cercana a BS-RoFormer en guitarra distorsionada; **sin licencia declarada**.
- **stems.cpp/demucs.cpp** portan HTDemucs v4 a C++ con ggml (sin Python en inferencia), con backends CPU/CUDA/Vulkan/Metal; los pesos GGUF publicados declaran MIT, aunque conviene verificar la cadena de licencia antes de redistribuir.
- MusicHammer (app MIT, Electron + sidecar Python, modelos descargados bajo demanda con su licencia visible) valida el patrón de producto: runtime descargado (~1,5 GB) y modelos (~0,7 GB) por separado.
- Meta presentó en diciembre de 2026 **DeFormer**, un modelo de investigación que separa hasta 12 stems; se deja como elemento a vigilar, no evaluado para producción.

**Implicancias**

- Worker sidecar con protocolo estable; Python/PyTorch/ONNX en el MVP y binario nativo ggml como evolución.
- Ningún peso se empaqueta: descarga bajo demanda, licencia visible por modelo y proveedores intercambiables. Para uso personal/no comercial `htdemucs_6s` es el predeterminado razonable; para distribución comercial habrá que resolver licencias.
- La clave de caché `(audio_hash, model_id, model_version, params_hash)` evita recomputar y permite convivir con varios modelos.

**Fuentes**

- MusicHammer (README con modelos, velocidades y licencias): <https://github.com/mimrock/musichammer>
- Demucs — issue #327 (licencia de pesos): <https://github.com/facebookresearch/demucs/issues/327>
- stems.cpp (HTDemucs v4 en C++/ggml): <https://github.com/betweentwomidnights/stems.cpp>
- demucs.cpp: <https://github.com/turbo/demucs.cpp>
- BS-RoFormer SW 6-stem ONNX: <https://huggingface.co/elicwhite/bs-roformer-sw-6stem-onnx>
- DeFormer (investigación, dic 2026): <https://huggingface.co/papers/2612.27220>

## 4. Shell de escritorio: Tauri 2 vs Electron

**Hallazgos**

- **Tauri 2** usa el WebView del sistema (WebView2 en Windows, WKWebView en macOS, WebKitGTK en Linux) con backend Rust; instaladores mucho más pequeños que Electron (comparativas de 2026 reportan ~1–60 MB vs ~100–300 MB) y un backend nativo ideal para el motor de audio. Core **2.13.1** y CLI 2.12.x a diciembre de 2026. Soporta *sidecars* (`externalBin`), plugin updater, pipelines de GitHub Actions y firma/notarización.
- **Electron 45.x** (dic 2026) empaqueta Chromium: renderizado y Web Audio idénticos en los tres SO, a costa de tamaño, memoria y de un proceso nativo/Node-API adicional para el motor.
- La cara débil de Tauri es **WebKitGTK en Linux**: reportes de 2026 describen FPS limitados, repintados costosos en ciertas configuraciones (NVIDIA/Hyprland) y problemas de empaquetado de AppImage con librerías de WebKit; también hay que considerar el rendimiento en equipos modestos. Las comparativas de arranque/memoria en reposo muestran diferencias menores entre ambos.
- La latencia de Web Audio (20–50 ms típicos) es insuficiente para monitorear guitarra con efectos; de ahí que el motor de audio sea nativo en cualquier caso.

**Implicancias**

- Se elige Tauri 2 con una **compuerta explícita** en Fase 0: spike S2 renderizando alphaTab en WebKitGTK. Si no cumple, se cambia el shell a Electron reutilizando la UI (React) y el core/motor (Rust/sidecar) sin rediseño.
- El motor de audio no vive en el WebView: esto hace que el shell sea reemplazable.

**Fuentes**

- Tauri — Releases del core: <https://v2.tauri.app/release/core>
- Tauri — Embedding External Binaries: <https://v2.tauri.app/develop/sidecar>
- Tauri — Distribute / GitHub pipelines: <https://v2.tauri.app/distribute/pipelines/github>
- Tauri — Updater: <https://v2.tauri.app/plugin/updater>
- Tauri — macOS Code Signing: <https://v2.tauri.app/distribute/sign/macos/>
- Comparativa Tauri/Electron (dic 2026, secundaria): <https://tech-insider.org/tauri-vs-electron-2026-team-skills-security-updates-verdict>
- WebKitGTK en Tauri 2 (nov 2026, secundaria): <https://blog.crstian.me/en/post/2026-11-10-wails-vs-tauri-linux>
- Experiencia con WebKitGTK (secundaria): <https://reddit.com/r/javascript/comments/1q6hts7/we_chose_tauri_over_electron_18_months_later>

## 5. Audio nativo en Rust

**Hallazgos**

- **CPAL** (RustAudio) abstrae hosts nativos: CoreAudio (macOS), WASAPI y ASIO opcional (Windows), ALSA y JACK (Linux), AAudio (Android); JACK también en macOS/Windows. `HostId` incluye `alsa`, `coreaudio`, `wasapi`, `asio`, `jack`. En ALSA, abrir `default` de forma exclusiva puede chocar con el servidor de audio; conviene documentar PipeWire/JACK.
- **ASIO:** desde octubre de 2025 Steinberg relicenció el SDK de VST3 como abierto y ASIO como **GPLv3 o propietario**, lo que permite usarlo en proyectos GPLv3. CPAL lo expone con la feature `asio` y el SDK correspondiente (Windows).
- **Time-stretch:** **Signalsmith Stretch** (C++ header-only, wrapper Rust) es **MIT** y funciona bien en cambios moderados de tono/tiempo. **Rubber Band** es GPL o requiere licencia comercial; se descarta para no condicionar la licencia.
- **Síntesis SoundFont:** **OxiSynth** (puro Rust, usado en tiempo real por Neothesia) y **rustysynth** (MIT, port de MeltySynth, apto para tiempo real y offline) existen como alternativas nativas a FluidSynth. Verificar rendimiento polifónico en el spike S5.
- **NAM:** existen implementaciones puras en Rust de Neural Amp Modeler (p. ej. `nam-rs`/`NeuralAmpModeler-rs`/`OpenSauce/nam-rs`) con inferencia orientada a tiempo real y sin asignaciones en el hilo de audio; los modelos `.nam` se comparten en la comunidad (TONE3000).
- **Hosting de plugins (Fase 4):** hay crates y proyectos incipientes de hosting VST3/CLAP en Rust (`vst3-host`, `simply-audio/nexus`); `nih-plug` (ISC) sirve para crear plugins propios VST3/CLAP. No es maduro aún para el MVP.
- **Medición de latencia/DAW de referencia:** los DAWs nativos usan ASIO/CoreAudio/ALSA-JACK con buffers pequeños (< 5–10 ms), mientras Web Audio suele quedar en 20–50 ms; confirma la decisión de motor nativo.

**Implicancias**

- Stack de audio: `cpal` + `symphonia` + `rubato` + `signalsmith-stretch` + `OxiSynth/rustysynth` + `realfft` + NAM en Rust.
- La licencia del proyecto (GPLv3 recomendada si será abierta y gratuita) define si se puede habilitar ASIO; WASAPI es el predeterminado en Windows.

**Fuentes**

- cpal — repositorio y hosts soportados: <https://github.com/RustAudio/cpal> · <https://docs.rs/cpal/latest/cpal/platform/enum.HostId.html>
- Steinberg ASIO SDK (GPLv3): <https://www.steinberg.net/developers/asiosdk-open/>
- Cobertura de prensa del relicenciamiento VST3/ASIO: <https://librearts.org/2025/11/steinberg-relicenses-vst3-and-asio/> · <https://cdm.link/open-steinberg-vst3-asio/>
- Signalsmith Stretch (MIT): <https://signalsmith-audio.co.uk/code/stretch/> · <https://github.com/Signalsmith-Audio/signalsmith-stretch>
- Rubber Band vs Signalsmith (secundaria): <https://www.practicesession.app/blog/signalsmith-stretch-deep-dive/>
- OxiSynth: <https://github.com/PolyMeilex/OxiSynth> · rustysynth: <https://github.com/sinshu/rustysynth>
- NAM: <https://www.neuralampmodeler.com/> · <https://github.com/OpenSauce/nam-rs> · <https://github.com/fabiohl/NeuralAmpModeler-rs>
- Hosting VST3/CLAP en Rust: <https://github.com/poucet/nexus> · <https://lib.rs/crates/vst3-host>

## 6. Guías de diseño web moderno aplicadas al prototipo

El prototipo HTML se construyó siguiendo las guías de **Modern Web Guidance** (skill `2026_12_03-43a3eefc`), recuperadas antes de escribir la interfaz:

- `html`: doctype, `lang`, semántica, `<search>`, `<dialog>` nativo con `form method="dialog"`, `popover`, `<details>`.
- `css-layout`: grid/flexbox, container queries, `overflow`, `dvh`, `scrollbar-gutter`.
- `accessibility`: landmarks, encabezados, listas, nombres accesibles, foco `:focus-visible`, regiones vivas, contraste, movimiento reducido.
- `content-first-noise-reduction`: sin modales al cargar, contenido primero, detalles secundarios plegados.
- `navigation-drawer` / `navbar`: navegación semántica y adaptativa con estado actual.
- `slider`: `<input type="range">` nativo estilizado, relleno sincronizado y foco visible.
- `dialog`: `<dialog>` modal nativo, sin roles redundantes, cierre por formulario.
- `persistent-toast-notifications`: toasts con `popover="manual"`, región notificadora, botón de cerrar y anuncio accesible.
- `drag-and-drop` / `dynamic-sort`: para el reordenamiento de efectos se eligieron controles visibles (botones mover) como alternativa accesible principal; el orden del DOM coincide con el visual y se anuncia el cambio.
- `forms`: etiquetas explícitas, ayudas asociadas, validación tras interacción.
- `drag-and-drop` / `dynamic-sort`: se añadió el arrastre desde una agarradera con indicador de inserción, auto-scroll en los bordes y anuncio de la nueva posición, manteniendo los botones de flecha como alternativa accesible principal.

**Fuentes y estética:** las tipografías del prototipo (Inter, Fraunces, JetBrains Mono, Anton y Silkscreen) se descargaron de Google Fonts bajo SIL Open Font License. La paleta «Grunge 91» y los temas de pedales son propios; la inspiración en el grunge de Seattle es estética (colores, texturas, época) y no usa logos ni arte de terceros. Ver [`07-temas-de-pedales.md`](07-temas-de-pedales.md).

## 7. Temas que quedan por investigar en Fase 0

- **Latencia y estabilidad con el hardware objetivo:** Linux (PipeWire/ALSA) + **Focusrite Scarlett 2i2** a 48 kHz, buffers 64–256; comparar monitoreo directo de la interfaz vs. monitoreo por software con efectos; documentar configuración de PipeWire/`rtkit`.
- Empaquetado multiplataforma del worker Python (tamaño, antivirus, firmas) vs binario nativo ggml.
- Modelo de licencia definitivo y viabilidad legal de una eventual distribución pública con modelos de separación.
- Calidad real de NAM en vivo con la guitarra del usuario y carga de CPU con la cadena completa.
- Evaluación de `OxiSynth` vs `rustysynth` con SoundFonts de distintos tamaños en el transporte nativo.
