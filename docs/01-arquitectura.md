# 01 · Arquitectura

> **Estado:** fase de planificación (diciembre 2026). Este documento define la arquitectura propuesta; todavía no hay código de aplicación.

## 1. Visión y alcance

**My Guitar Home** es una app de escritorio para Linux, macOS y Windows centrada en las **tabs**. Alrededor de una tab (guitarra, bajo o batería) se agrupan cuatro capacidades:

1. **Buscar / importar tabs** de canciones y guardarlas en una biblioteca local.
2. **Estudiar la tab**: verla renderizada, cambiar de instrumento, reproducir la pista con síntesis MIDI, bajar velocidad, hacer bucles y seguir el cursor.
3. **Tocar sobre la canción**: vincular un audio propio, separarlo en *stems* (voces, batería, bajo, guitarra, piano, otros), silenciar la guitarra original y tocar encima.
4. **Conectar la guitarra**: detectar la interfaz de audio, monitorear la entrada y construir una **cadena de efectos propia** (pedalboard) que suene junto con la mezcla.

Todo gira alrededor del mismo objeto: la **canción de la biblioteca**, que reúne su tab, su audio, sus stems, su rig y el progreso de práctica.

**Fuera de alcance para el MVP** (candidatos a fases posteriores): edición de partituras, grabación multipista tipo DAW, hosting de plugins de terceros, publicación de tabs, sincronización en la nube y app móvil.

### Flujos principales

```
                         ┌──────────────────────────────────────────────┐
                         │              CANCIÓN (biblioteca)            │
                         │  tab · pistas · audio · stems · rig · progreso│
                         └──────────────────────────────────────────────┘
                              ▲                ▲                  ▲
             Buscar/Importar  │     Practicar  │        Tocar     │  Armar rig
                              │                │                  │
                        ┌─────┴─────┐    ┌─────┴─────┐      ┌─────┴─────┐
                        │  Buscar   │───▶│  Práctica │◀────▶│ Guitarra  │
                        │ Biblioteca│    │  (tab +   │      │ (pedal-   │
                        └───────────┘    │  mezcla)  │      │  board)   │
                                         └───────────┘      └───────────┘
```

## 2. Principios de diseño

1. **La tab manda.** La navegación y los flujos giran alrededor de la tab y de la canción; el rig y la mezcla son herramientas al servicio de practicarla.
2. **El audio nunca depende de la UI.** El motor de audio corre en su propio hilo/callback nativo en Rust. El WebView solo dibuja y envía órdenes; nunca toca muestras en tiempo real.
3. **Proveedores enchufables.** Catálogo de tabs, modelos de separación de stems, formatos de tab y efectos se conectan mediante interfaces bien definidas. Cambiar de modelo o de fuente no obliga a reescribir la app.
4. **Local y offline primero.** Biblioteca, audio, stems, modelos y presets viven en el computador del usuario. Solo se accede a la red para búsquedas puntuales del catálogo y descargas explícitas (modelos, SoundFonts, actualizaciones).
5. **Licencias explícitas por componente.** Cada modelo descargado, librería y fuente de contenido muestra su licencia. Nada con licencia dudosa se empaqueta silenciosamente en el instalador.
6. **Separación de flujos.** `Buscar`, `Biblioteca`, `Práctica`, `Guitarra` y `Ajustes` son secciones independientes que comparten un mismo estado de canción y de dispositivo.

## 3. Decisión central: dónde corre el audio

La app necesita, en el mismo instante y con baja latencia:

- reproducir stems de la canción (con cambio de velocidad sin cambiar el tono);
- reproducir la tab con síntesis MIDI (batería, bajo, guitarra, etc.);
- procesar la guitarra en vivo por una cadena de efectos;
- mezclar todo y enviarlo a la salida;
- mantener un reloj de transporte exacto que también controla el cursor de la tab.

### Opciones evaluadas

| Opción | Ventajas | Problemas | Veredicto |
| --- | --- | --- | --- |
| **Web Audio API** (AudioWorklet) + `getUserMedia` | Rápido de prototipar, alphaTab ya trae synth Web Audio | Latencia y consistencia variables (WebKitGTK en Linux, WebView2, WKWebView); sin ASIO ni selección fina de dispositivo; entrada y salida en contextos distintos; hosting de plugins nativo inviable | Solo como fallback de reproducción de tab aislada |
| **Electron + Chromium + audio nativo** | Renderizado idéntico en los 3 SO; ecosistema JS | Instalador y memoria grandes; igual hace falta motor nativo para guitarra/ASIO; IPC extra con el motor | Plan B si Tauri/WebKitGTK no rinde en la Fase 0 |
| **Tauri 2 + motor de audio nativo en Rust (CPAL)** | Instalador liviano; backend Rust comparte proceso con el core; CPAL cubre CoreAudio, WASAPI/ASIO, ALSA/JACK; DSP propio en Rust; un solo reloj de transporte | Más trabajo inicial (hilos en tiempo real, DSP); WebKitGTK en Linux requiere validación temprana | **Elegida** |

> **Decisión D-01:** shell **Tauri 2** con UI **React + TypeScript** y motor de audio nativo en **Rust** dentro del backend. El hilo de audio es dueño de todo el grafo; el WebView solo manda comandos y recibe estado a ~30–60 Hz.
>
> **Compuerta de la Fase 0:** medir renderizado de alphaTab y fluidez en WebKitGTK (Linux). Si no cumple, se cambia el shell a Electron reutilizando el mismo frontend y el mismo motor/sidecar, sin tocar la arquitectura de audio.

### Rol de alphaTab

[alphaTab](https://alphatab.net) 1.9 (MPL-2.0) se usa para **importar, modelar, renderizar y exportar** la partitura, no para reproducir audio en producción:

- Importa Guitar Pro `.gp3`–`.gp8`, MusicXML `.musicxml/.mxl`, Capella `.capx` y alphaTex.
- Renderiza tablatura, pentagrama y **tablatura de percusión** (batería), con cursor, selección y layout adaptable.
- Expone el modelo de la partitura (pistas, compases, *tick* ↔ tiempo) y exporta **SMF MIDI 1.0**; de ahí el motor nativo obtiene los eventos para sintetizar la pista.
- Trae sincronización con medios externos (`IExternalMediaHandler`): el cursor sigue un transporte externo (el nuestro) en vez del sintetizador Web Audio.
- **No** se usa su sintetizador Web Audio como ruta principal; queda solo como respaldo opcional para "escuchar la tab" si el spike de síntesis nativa falla.

## 4. Vista de componentes

```mermaid
flowchart LR
    subgraph UI["UI · WebView (React + TypeScript + Vite)"]
        V1["Buscar"]
        V2["Biblioteca"]
        V3["Práctica<br/>alphaTab + cursor + mezcla"]
        V4["Guitarra<br/>pedalboard + afinador"]
        V5["Ajustes / Onboarding"]
    end

    subgraph CORE["Core Rust (backend Tauri)"]
        CMD["Comandos y eventos IPC"]
        LIB["Biblioteca<br/>SQLite + FTS5"]
        SRCH["Proveedores de catálogo<br/>(Local, Songsterr Search)"]
        IMP["Importador de tabs/audio<br/>hash + metadatos + MIDI"]
        STEM["Orquestador de stems<br/>cola, progreso, caché"]
        RIG["Gestor de rig<br/>presets JSON + modelos"]
    end

    subgraph AUDIO["Motor de audio (hilo RT + hilos de control)"]
        DEV["Dispositivos CPAL<br/>salida + entrada"]
        TR["Transporte<br/>reloj de muestras"]
        PLAY["Reproductores<br/>stems + time-stretch<br/>synth MIDI (SoundFont)"]
        FX["Cadena FX<br/>DSP propio + NAM + IR"]
        MIX["Mezclador<br/>ganancias, mute/solo, latencia"]
    end

    subgraph WORKER["Stem Worker (sidecar)"]
        W1["Python + PyTorch/ONNX<br/>(MVP)"]
        W2["C++ ggml nativo<br/>(fase posterior)"]
    end

    subgraph STORE["Almacenamiento local"]
        DB[("library.db")]
        FILES["audio/, stems/, models/,<br/>soundfonts/, presets/, cache/"]
    end

    NET["Songsterr /api/search<br/>(solo catálogo + enlace)"]
    DL["Descargas explícitas<br/>modelos · SoundFont"]

    V1 & V2 & V3 & V4 & V5 --> CMD
    CMD --> LIB & SRCH & IMP & STEM & RIG
    CMD <--> TR
    CMD <--> FX
    CMD <--> RIG
    LIB --> DB
    IMP --> DB
    IMP --> FILES
    SRCH --> NET
    STEM --> DB
    STEM <--> W1
    STEM -.-> W2
    W1 & W2 --> FILES
    STEM --> DL
    TR --> PLAY --> MIX
    MIX --> FX
    DEV --> FX
    FX --> MIX --> DEV
    TR -. posición / medidores .-> CMD
    PLAY --> FILES
```

### 4.1 Frontend (UI)

- **React + TypeScript + Vite**, estado con **Zustand** (estado de UI, canción activa, transporte, dispositivo) y llamadas tipadas a Tauri (`invoke` / `listen`).
- **alphaTab** en un contenedor propio: carga el archivo del tab, renderiza, administra cursor/selección y entrega el MIDI/tiempo al core.
- **Sin librería de componentes pesada**: sistema de diseño propio con *design tokens* CSS (colores, tipografía, espaciado, radios) y componentes accesibles. La app es de escritorio pero adaptable; el foco está en teclado y ratón.
- Secciones: `Buscar`, `Biblioteca`, `Práctica`, `Guitarra`, `Ajustes`; diálogos nativos (`<dialog>`) para importar, confirmar borrados y onboarding.
- El WebView **no** abre dispositivos de audio ni procesa muestras; solo dibuja medidores y el cursor a partir de eventos del core.

### 4.2 Core Rust (backend Tauri)

| Módulo | Responsabilidad |
| --- | --- |
| IPC / comandos | API tipada para la UI; eventos con *rate limit*: posición de transporte (60 Hz máx.), medidores (30 Hz), progreso de stems (4 Hz), cambio de dispositivos |
| Biblioteca | CRUD de canciones, pistas, assets, stems, presets y progreso sobre SQLite + FTS5 |
| Proveedores de búsqueda | `SearchProvider` con implementaciones `Local`, `SongsterrCatalog` (y futuras). Devuelven `SearchResult` normalizados |
| Importador | Detecta formato por extensión/contenido, valida, calcula hash, extrae metadatos, guarda archivo original y registra la canción |
| Orquestador de stems | Cola de trabajos (un trabajo pesado a la vez por defecto), lanza el sidecar, traduce progreso, cancela, valida hashes y registra el `StemSet` |
| Gestor de rig | Catálogo de efectos disponibles, presets JSON, asignación canción ↔ preset, persistencia |
| Registro de modelos | Catálogo de modelos de separación/SoundFonts con tamaño, SHA-256, licencia, backends y estado de instalación |

### 4.3 Motor de audio (Rust + CPAL)

Corre como hilos dentro del proceso Tauri (crate `audio-engine`), separado del core por canales lock-free.

```
                       ┌─────────────────────────── hilo de audio (tiempo real) ───────────────────────────┐
Entrada (guitarra) ──▶ │  captura → ganancia → CADENA FX → mute/vol → suma ─▶ limitador → salida (CPAL)      │
                       │                                      ▲                                             │
Stems (WAV/FLAC)  ──▶  │  reproductores + time-stretch ───────┤                                             │
MIDI (alphaTab)   ──▶  │  synth SoundFont (OxiSynth/rustysynth)┤                                             │
Metrónomo         ──▶  │  generador de clic ──────────────────┘                                             │
                       │  Reloj de transporte: posición en muestras, loop, count-in, velocidad              │
                       └────────────────────────────────────────────────────────────────────────────────────┘
```

- **Dispositivos**: CPAL con host nativo (CoreAudio en macOS; WASAPI por defecto y ASIO opcional en Windows; ALSA/JACK–PipeWire en Linux). Detección de *hot-plug* y validación de que entrada y salida compartan reloj cuando corresponda.
- **Transporte**: reloj por muestras; reproduce stems y eventos MIDI alineados; aplica bucle, velocidad (con *time-stretch* independiente de tono) y *count-in*.
- **Reproductor de stems**: buffers decodificados en memoria (WAV/FLAC) con `symphonia` + `rubato`; *time-stretch* con **Signalsmith Stretch** (MIT) solo cuando la velocidad ≠ 1×.
- **Síntesis MIDI**: SoundFont 2/3 con un sintetizador puro Rust (**OxiSynth** / `rustysynth`), alimentado por el MIDI/plan de tiempos exportado de alphaTab. Permite mute/solo y volumen por pista (guitarra, bajo, batería…).
- **Guitarra en vivo**: captura mono (canal seleccionable) → cadena FX → mezclador. **Monitoreo por software** con compensación de latencia; la latencia total se muestra en la UI.
- **Reglas de tiempo real**: sin asignaciones de memoria, sin locks, sin I/O ni `println!` en el callback; parámetros suavizados; comunicación por *ring buffers*/canales; contadores de *xruns* y CPU expuestos a la UI.
- **Compensación de latencia**: los stems/MIDI se retrasan lo necesario para alinearse con la entrada monitoreada; offsets por dispositivo persistidos en ajustes.

### 4.4 Cadena de efectos (DSP propio)

- **Crate `dsp`** con un trait `Effect` (preparar con sample rate/bloque, procesar bloque, parámetros suavizados, reset) y registro de tipos disponibles.
- **Efectos propios incluidos en el MVP del rig**: Noise Gate, Compresor, Overdrive, Distortion, Ecualizador de 3 bandas, Chorus, Delay, Reverb.
- **Amplificador y gabinete**: modelos **Neural Amp Modeler (NAM)** cargados con una implementación pura Rust (p. ej. `nam-rs` / `NeuralAmpModeler-rs`), y **cabinet IR** por convolución particionada FFT. Los modelos `.nam` y los IR son archivos del usuario/descargables con su licencia.
- **Cadena en serie** en el MVP (entrada → efectos en orden → salida), con bypass por efecto, orden editable y parámetros en tiempo real. Ruteo paralelo/escenas queda para después.
- **Presets** en JSON portable; un preset puede asignarse a una canción, y la UI de práctica puede mostrar y cambiar el preset activo.
- **Temas de pedales**: la cadena se viste con paquetes declarativos (tokens visuales + arte SVG + efectos firma + presets temáticos) que no ejecutan código. Cambiar de tema cambia la piel y el catálogo de efectos firma disponibles, sin alterar la cadena ni los parámetros del usuario. Ejemplos: *Grunge 91* (Fuzz + preset Garaje 91), *8-bit* (Bitcrusher + preset Arcade 8-bit), *Bleach*. Especificación completa en [`07-temas-de-pedales.md`](07-temas-de-pedales.md).
- **Fase posterior**: hosting de plugins de terceros (VST3/CLAP; AU en macOS) mediante crates nativos de Rust (p. ej. `vst3-host`/`nexus`), fuera del alcance inicial.

### 4.5 Stem Worker (sidecar)

La separación es offline, pesada y evoluciona rápido; por eso se aísla en un **proceso sidecar** con un protocolo estable por *stdio* (JSON por línea):

```
UI ──▶ Core: separate(song_id, audio_hash, model_id)
Core ──▶ Worker (stdin): {"cmd":"separate", "input": "...", "model":"htdemucs_6s", "out_dir":"..."}
Worker ─▶ Core (stdout): {"event":"progress","job":"…","pct":42}
Worker ─▶ Core (stdout): {"event":"done","stems":{...},"sample_rate":44100}
Core: valida archivos → guarda StemSet → avisa a la UI
```

- **MVP**: worker en **Python** con PyTorch / ONNX Runtime (estilo `audio-separator`) descargado/instalado bajo demanda junto con el runtime, para no inflar el instalador. El modelo se descarga aparte con licencia visible.
- **Fase posterior**: reemplazar el worker por un binario nativo en C++ con **ggml/stems.cpp** (HTDemucs v4 en CPU/CUDA/Metal/Vulkan) u ONNX Runtime en Rust. El protocolo no cambia.
- **Modelos enchufables** (a la fecha, dic 2026):

| Modelo | Stems | Velocidad CPU aprox. | Licencia de pesos | Uso propuesto |
| --- | --- | --- | --- | --- |
| `htdemucs_6s` (Demucs v4) | 6: voces, batería, bajo, guitarra, piano, otros | ~1× la duración de la canción | Código MIT; pesos **solo uso científico** según el maintainer | Predeterminado "Equilibrado" en builds personales/no comerciales |
| BS-RoFormer SW | 6 (mismos) | ~5–10× la duración en CPU; mucho más rápido con GPU NVIDIA | Sin licencia declarada | Opción "Máxima calidad" (descarga opcional) |
| Mel-RoFormer Guitar | 2: guitarra / resto | ~2–3× la duración en CPU | Sin licencia declarada | Opción ligera "Solo quitar guitarra" |

> **Decisión D-05:** ningún peso de modelo se incluye en el instalador. La app descarga modelos bajo demanda, muestra su licencia y permite cambiarlos. Para una futura distribución comercial habrá que obtener modelos con licencia compatible o licenciar los existentes; la arquitectura de proveedores lo permite sin rediseño.

### 4.6 Búsqueda y fuentes de tabs

| Proveedor | Qué entrega | Límites / notas |
| --- | --- | --- |
| **Biblioteca local** | Tabs importadas por el usuario + metadatos (título, artista, instrumentos, afinación, dificultad, BPM) | Búsqueda en SQLite FTS5, 100 % offline |
| **Catálogo Songsterr** | Búsqueda de canciones por texto, instrumento, afinación y dificultad (`GET https://www.songsterr.com/api/search`, API pública documentada en su `openapi.json`) | Solo catálogo y enlace a la ficha en Songsterr (`User-Agent` identificable; filtrado por país). **No** se descargan tabs crudos ni se automatiza su reproductor |
| **Importar archivo / alphaTex** | Tab en formato Guitar Pro, MusicXML, Capella o alphaTex | El usuario aporta el archivo; se guarda en su biblioteca local |
| **Comunidad / catálogo propio** (futuro) | Tabs open-source con licencia explícita | Requiere definir contenido y licencias; fuera del MVP |

> **Decisión D-06:** el catálogo sirve para **descubrir y enlazar**. Para practicar dentro de la app, la canción debe estar en la biblioteca como tab importada o como contenido propio/licenciado. La política de Songsterr (su `ai.txt` y sus términos) prohíbe scrapear páginas o endpoints de datos crudos, y automatizar funciones Plus; no lo haremos. Su servidor MCP oficial con OAuth del usuario podría explorarse más adelante para funciones de cuenta, pero no es una dependencia del MVP.

### 4.7 Audio de la canción

El audio original lo aporta el usuario (MP3, FLAC, WAV, OGG, M4A/AAC) y se asocia a una canción de la biblioteca. No se descarga audio de plataformas de streaming. Sincronizar un video de YouTube como referencia visual (sin extraer su audio) es una mejora opcional posterior usando el mismo `IExternalMediaHandler` de alphaTab.

## 5. Flujos clave (secuencia)

### A. Encontrar/importar una tab y guardarla

```mermaid
sequenceDiagram
    actor U as Usuario
    participant UI as UI (Buscar)
    participant Core as Core Rust
    participant DB as SQLite
    participant CAT as Songsterr /api/search

    U->>UI: Escribe "luna de cobre", filtra Guitarra
    UI->>Core: search_catalog(pattern, inst, diff, from)
    Core->>CAT: GET /api/search?pattern=…&inst=guitar
    CAT-->>Core: records[] (tracks, dificultad, afinación, revisión)
    Core-->>UI: resultados normalizados
    U->>UI: "Tengo el archivo…" → elige .gp
    UI->>Core: import_tab(path)
    Core->>Core: detecta formato, valida, hash, extrae metadatos
    Core->>DB: inserta canción + pistas
    Core-->>UI: song (biblioteca actualizada)
    UI-->>U: "Añadida a tu biblioteca" → Practicar
```

### B. Practicar: abrir tab, ver y escuchar

1. Biblioteca → **Practicar** carga la canción activa.
2. alphaTab importa/renderiza el tab; la UI obtiene pistas y el MIDI/plan de tiempos y lo envía al core.
3. El usuario elige pista (Guitarra / Bajo / Batería); el visor muestra la tablatura correspondiente.
4. Al pulsar *Play*, el transporte nativo avanza; la UI usa la posición del transporte para mover el cursor (sincronización con medio externo de alphaTab).
5. Fuente **Tab (MIDI)**: el synth nativo reproduce las pistas de la tab; se puede silenciar/solo/volumen por pista. Fuente **Stems**: suena el audio separado de la canción.

### C. Añadir audio y separar stems (quitar la guitarra)

```mermaid
sequenceDiagram
    actor U as Usuario
    participant UI as UI (Práctica)
    participant Core as Core
    participant W as Stem Worker
    participant FS as Disco

    U->>UI: "Añadir audio" (elige canción.mp3)
    UI->>Core: attach_audio(song_id, path)
    Core->>Core: decodifica, normaliza a WAV de trabajo, hash
    U->>UI: "Separar pistas" (modelo Equilibrado)
    UI->>Core: separate_stems(song_id, model_id)
    Core->>W: separate(input, model, out_dir)
    loop progreso
        W-->>Core: progress(pct)
        Core-->>UI: evento stem_progress
    end
    W-->>Core: done(stems)
    Core->>FS: guarda stems + StemSet (hash, modelo, versión)
    Core-->>UI: stems_ready
    U->>UI: Modo "Sin guitarra"
    UI->>Core: set_mix(guitar.muted=true)
    Core-->>UI: mezcla actualizada (stems sin guitarra + entrada de guitarra)
```

- La cola permite cancelar; si se cierra la app, el trabajo se marca pendiente y se puede reanudar.
- La clave de caché es `(audio_hash, model_id, model_version, ajustes)`, así que re-separar o cambiar de modelo no pisa stems válidos.

### D. Tocar encima con la guitarra

```
Guitarra → interfaz USB → [captura CPAL] → gate/comp/drive/amp/cab/delay/reverb → mezcla
Stems sin guitarra (o MIDI) ───────────────────────────────────────────────────────▶ mezcla → salida
                                      transporte (mismo reloj) → cursor de la tab
```

- El usuario ve el medidor de entrada, el preset activo y la latencia; puede abrir el pedalboard sin salir de la práctica.
- El modo **Sin guitarra** silencia el stem de guitarra; **Solo guitarra** aísla el original para estudiar; los botones M/S permiten mezclas personalizadas.

### E. Armar la cadena de efectos

- Guitarra → **Añadir efecto** (diálogo con catálogo) → el efecto se agrega al final de la cadena.
- Reordenar con botones visibles (accesibles por teclado) o arrastre; el orden visual coincide con el orden del DOM y del audio.
- Seleccionar un pedal abre su inspector con parámetros; los cambios se aplican en tiempo real con suavizado.
- Guardar/duplicar presets y asignarlos a canciones.

## 6. Sincronización, latencia y rendimiento

| Tema | Propuesta |
| --- | --- |
| Reloj | Posición del transporte en muestras a 48/44.1 kHz; única fuente de verdad para stems, MIDI, metrónomo y cursor |
| Cursor | La UI interpola la posición recibida (~60 Hz máx.) y actualiza el cursor de alphaTab; en el prototipo se simula con `requestAnimationFrame` |
| Entrada → monitoreo | Cadena nativa con buffer bajo (64–256 muestras); la UI informa latencia estimada ida y vuelta y contadores de *xruns* |
| Alineación | Compensación de latencia aplicada a stems/MIDI respecto de la entrada monitoreada; offsets por dispositivo |
| Cambio de velocidad | *Time-stretch* por stem con Signalsmith Stretch; el transporte avanza en tiempo real escalado; el pitch se mantiene |
| Presupuesto | Arranque < 2 s; UI a 60 fps durante reproducción; callback de audio sin asignaciones; CPU en reposo baja |
| Metas de audio | Windows: WASAPI compartido usable y ASIO opcional; macOS: CoreAudio; Linux: PipeWire vía ALSA/JACK |

## 7. Seguridad y privacidad

- **Capabilities de Tauri** mínimas: sin shell abierto; permisos de archivo limitados a diálogos y carpeta de datos; HTTP solo hacia los endpoints declarados (catálogo, descargas de modelos).
- **Privacidad**: audio del usuario, stems y biblioteca no salen del equipo; sin telemetría por defecto.
- **Integridad**: modelos, SoundFonts y actualizaciones se verifican con SHA-256/firmas; el updater de Tauri usa clave pública propia.
- **Contenido**: la UI distingue claramente fuente local vs. catálogo y muestra avisos de licencia de modelos descargados.

## 8. Riesgos arquitectónicos y mitigaciones

| Riesgo | Impacto | Mitigación |
| --- | --- | --- |
| WebKitGTK lento o con fallos de renderizado de alphaTab en Linux | Alto | Spike en Fase 0 con fixture real; si falla, shell Electron reutilizando UI + core + motor |
| Latencia o glitches de audio según SO y driver | Alto | CPAL + host nativo; buffer configurable; medir en los 3 SO desde la Fase 0; mostrar latencia y *xruns* |
| Pesos de modelos con licencia restrictiva o sin declarar | Alto (si se distribuye) | Descarga opcional con licencia visible; catálogo de modelos enchufable; no empaquetar pesos |
| Separación lenta en CPU sin GPU | Medio | Modelo "Equilibrado" (~1× duración), cola en segundo plano, opción 2-stems ligera, aceleración GPU opcional |
| Tiempo de desarrollo del motor nativo (transporte, synth, time-stretch, FX) | Alto | Spikes separados con criterios de éxito; usar crates probados; recortar alcance del MVP antes que calidad de audio |
| Restricciones de Songsterr/copyright | Alto | Solo búsqueda + enlace; importación local; futuro catálogo propio con licencias |
| ASIO y licencia del proyecto | Medio | WASAPI por defecto; ASIO solo si se adopta GPLv3 o licencia Steinberg adecuada |
| Desviarse hacia un DAW completo | Medio | Roadmap por fases con criterios de salida; plugins de terceros y multipista recién en Fase 4 |

## 9. Decisiones resumidas (ADR)

| ID | Decisión | Estado |
| --- | --- | --- |
| D-01 | Tauri 2 + React/TS + motor de audio nativo Rust (CPAL) | Aceptada, con compuerta Fase 0 (fallback Electron) |
| D-02 | alphaTab para importar/renderizar/exportar y sincronizar cursor; no para síntesis principal | Aceptada |
| D-03 | Síntesis MIDI nativa con SoundFont (OxiSynth/rustysynth) alimentada por MIDI de alphaTab | Aceptada, sujeta a spike |
| D-04 | Stems en sidecar con protocolo JSON por stdio; Python en MVP, nativo después | Aceptada |
| D-05 | Modelos de separación descargados bajo demanda con licencia visible | Aceptada |
| D-06 | Catálogo Songsterr solo para búsqueda y enlace; práctica con tab importada/local | Aceptada |
| D-07 | Efectos propios en Rust (`dsp`); NAM + IR para amp/cab; plugins de terceros en Fase 4 | Aceptada |
| D-08 | Licencia del proyecto y política ASIO | **Aceptada: GPL-3.0-or-later** (`LICENSE`); habilita ASIO vía GPLv3 (ver `08-licencias-en-simple.md`) |
| D-09 | Temas de pedales declarativos (piel visual + efectos firma + presets), sin código ejecutable | Aceptada (ver `07-temas-de-pedales.md`) |
| D-10 | Entorno principal de pruebas: Linux + PipeWire/ALSA + Focusrite Scarlett 2i2; CI multiplataforma | Aceptada |
| D-11 | Edición rápida del rig actual en un **modal** desde Práctica; añadir/quitar/arrastrar y el inspector completo viven en la página `Guitarra`; estado compartido | Aceptada |
| D-12 | Interfaz con navbar superior (sin sidebar) y máximo ancho para la tab; estética grunge cruda | Aceptada |

### Entorno objetivo de desarrollo

- **SO principal:** Linux. Motor de audio sobre PipeWire (ALSA/JACK), con Plan B de host nativo si aparece fricción con la Scarlett.
- **Interfaz:** Focusrite Scarlett 2i2 (USB). Pruebas de latencia y *hot-plug* con buffer 64–256 a 48 kHz; monitoreo directo vs. monitoreo por software con efectos.
- **macOS y Windows:** compilación y pruebas de humo en CI desde la Fase 0; pruebas de audio con hardware prestado o betatesters.

Los detalles de stack, UI, datos y plan están en los documentos siguientes.
