# 02 · Stack tecnológico, lenguajes y licencias

> Versiones y estados de librerías consultados en **diciembre de 2026**. Al iniciar la implementación se fijan versiones exactas con lockfiles y se re-verifica cada licencia.

## 1. Lenguajes

| Lenguaje | Dónde se usa | Por qué |
| --- | --- | --- |
| **TypeScript** | UI (React), integración con alphaTab, estado, pruebas de frontend | Ecosistema para interfaces ricas y tipado estático; es el runtime nativo de alphaTab (JS) |
| **Rust** | Backend Tauri, biblioteca local, motor de audio, DSP, orquestación de stems, IPC | Rendimiento y seguridad de memoria para audio en tiempo real; CPAL y el ecosistema de crates de audio; un solo binario nativo |
| **Python** (temporal, aislado) | Stem Worker del MVP (inferencia con PyTorch/ONNX) | Los modelos de separación actuales se distribuyen en ese ecosistema; el sidecar se reemplaza luego por C++ nativo sin cambiar el protocolo |
| **SQL** | SQLite (+ FTS5) | Biblioteca, búsqueda local, metadatos, migraciones |
| **CSS + HTML** | Sistema de diseño y componentes | Sin dependencias pesadas; control total de accesibilidad y tokens |
| **YAML / Shell** | GitHub Actions, scripts de build | CI/CD multiplataforma y empaquetado |

**Descartados como lenguajes principales:** C++/JUCE para toda la app (más costo de desarrollo y portabilidad que Rust+Tauri; se reserva para el worker nativo opcional), Dart/Flutter (sin runtime maduro para alphaTab), C#/.NET (alphaTab tiene runtime .NET, pero el ecosistema de audio/CPAL y la portabilidad de Tauri encajan mejor con Rust), Python para el motor de audio (no apto para tiempo real de baja latencia).

## 2. Stack por capa

| Capa | Elección | Versión de referencia (dic 2026) | Licencia | Alternativas evaluadas |
| --- | --- | --- | --- | --- |
| Shell de escritorio | **Tauri 2** (core 2.13.x, CLI 2.12.x) | 2.13.x | MIT / Apache-2.0 | Electron 45 (plan B), Wails |
| UI | **React 19 + TypeScript + Vite** | React 19.x, Vite 7.x | MIT / Apache-2.0 | Svelte, Solid; React tiene mejor integración con alphaTab y más comunidad |
| Estado UI | **Zustand** | 5.x | MIT | Redux Toolkit, Jotai |
| Render de tabs | **alphaTab** (`@coderline/alphatab`) | **1.9.0** | **MPL-2.0** | Songsterr API (no), VexFlow (no hace tablatura/player GP), TuxGuitar (Java) |
| Motor de audio / I/O | **Rust + CPAL** | cpal 0.17.x | MIT / Apache-2.0 | JACK/PipeWire directo, PortAudio, JUCE |
| Decodificación de audio | **symphonia** (MP3, FLAC, AAC/M4A, OGG/Vorbis, WAV, ALAC) | 0.5.x (verificar) | MPL-2.0 | ffmpeg (GPL/LGPL, binario externo), rodio |
| Re-muestreo | **rubato** | última estable | MIT | libsamplerate (GPL/BSD dual) |
| Time-stretch / pitch | **Signalsmith Stretch** (Rust wrapper `signalsmith-stretch`) | 0.1.x | **MIT** | Rubber Band (**GPL/comercial**, descartado), SoundTouch (LGPL) |
| Síntesis MIDI (SoundFont) | **OxiSynth** o **rustysynth** (puro Rust) | — | MIT (verificar al fijar) | alphaTab AudioWorklet synth (respaldo), FluidSynth (LGPL, C) |
| FFT / IR / DSP | `realfft` (+ crates propios de filtros), **NAM puro Rust** (`nam-rs` / `NeuralAmpModeler-rs`) | — | MIT/Apache-2.0 (verificar) | C++ NAM core, JUCE dsp |
| Base de datos | **SQLite + FTS5** vía `rusqlite` | SQLite 3.5x | Dominio público | sled, DuckDB |
| HTTP / catálogo | `reqwest` (rustls) contra `https://www.songsterr.com/api/search` | — | MIT/Apache-2.0 | — |
| Conversión de audio → WAV de trabajo | `symphonia` + `hound` (WAV) | — | MIT | — |
| Stem Worker (MVP) | **Python 3.12 + PyTorch / ONNX Runtime** (pipeline tipo `audio-separator`) | — | PSF / BSD / MIT | Solución nativa C++ ggml (`stems.cpp`/`demucs.cpp`, MIT) en fase posterior |
| Empaquetado UI | Vite + TypeScript; CSS Modules/tokens propios | — | — | Tailwind (opcional; el prototipo usa CSS propio) |
| Tipografías (UI y temas) | **Anton, Inter, Fraunces, JetBrains Mono, Silkscreen** | — | SIL Open Font License | Solo fuentes locales empaquetadas; sin CDN en runtime |
| Temas de pedales | Paquetes declarativos `theme.json` + CSS variables + SVG + presets | — | Propia (CC BY 4.0 o GPLv3) | Ver [`07-temas-de-pedales.md`](07-temas-de-pedales.md) |
| Pruebas UI | Vitest + Testing Library + Playwright | — | MIT | — |
| CI/CD | GitHub Actions + `tauri-action`; updater de Tauri | — | — | — |

> **Por qué alphaTab:** es la única librería abierta y madura (16 años, MPL-2.0) que importa **Guitar Pro 3–8 + MusicXML + Capella + alphaTex**, renderiza **tablatura de guitarra, bajo y percusión** y ofrece cursor, mezcla por pista, exportación **MIDI** y sincronización con **medios externos**. No existe una alternativa nativa Rust con esa cobertura.

## 3. Hosts de audio por sistema operativo

| SO | Host de CPAL | Notas |
| --- | --- | --- |
| **macOS** | CoreAudio | Selección de dispositivo de entrada/salida y frecuencia; sin drivers extra |
| **Windows** | **WASAPI** (predeterminado) · **ASIO** (opcional) | WASAPI compartido para uso general. ASIO requiere el ASIO SDK y su licencia; desde octubre de 2025 Steinberg lo ofrece como **GPLv3 o propietaria**. Si el proyecto es GPLv3, ASIO es viable |
| **Linux** | ALSA y JACK (PipeWire lo expone vía ambos) | Probar en PipeWire y JACK; documentar permisos de audio en tiempo real/`rtkit` |

La app detecta y permite elegir dispositivo de salida, dispositivo de entrada, canal, frecuencia de muestreo y tamaño de buffer (64–1024 muestras). El host se selecciona automáticamente según el SO, con opción avanzada.

**Entorno objetivo inicial (decidido):** desarrollo y pruebas principales en **Linux** (PipeWire vía ALSA/JACK) con una interfaz **Focusrite Scarlett 2i2** (entrada USB clase compliant, 2 in / 2 out) a 48 kHz. En la Scarlett conviene decidir entre el monitoreo directo del hardware (latencia cero para escucharte, pero sin efectos) y el monitoreo por software del motor (con efectos, compensando latencia). El CI y los builds cubren igualmente macOS y Windows; las pruebas de audio en esos SO se hacen con hardware prestado o reportes de beta.

## 4. Estructura propuesta del repositorio

```
my-guitar-home/
├── package.json                 # frontend (Vite + React + TS)
├── src/                         # UI React/TypeScript
│   ├── app/                     # shell, router de vistas, providers
│   ├── features/
│   │   ├── search/              # Buscar
│   │   ├── library/             # Biblioteca
│   │   ├── practice/            # Práctica: alphaTab, transporte, mezcla
│   │   ├── rig/                 # Guitarra: pedalboard, inspector, afinador
│   │   └── settings/            # Ajustes, onboarding
│   ├── components/              # design system (Button, Dialog, Slider…)
│   ├── lib/                     # IPC tipado, formato, hooks
│   └── styles/                  # tokens, temas claro/oscuro
├── src-tauri/                   # shell Tauri (comandos, capabilities, config)
├── crates/                      # workspace Cargo
│   ├── core/                    # biblioteca, proveedores, importador, rig, modelos
│   ├── audio-engine/            # CPAL, transporte, reproductores, synth
│   ├── dsp/                     # efectos, NAM, IR, parámetros
│   └── stem-protocol/           # tipos y framing del sidecar
├── worker/                      # stem worker (Python MVP; luego binario nativo)
├── docs/                        # esta documentación
├── design/                      # prototipo HTML y fuentes
└── fixtures/                    # tabs de prueba (dominio público/propias), audios cortos
```

## 5. Herramientas de desarrollo

- **Node.js 24 LTS+**, npm (el entorno actual trae Node 26 y npm 11; no requiere pnpm). **Rust stable** (edition 2024) con `rustfmt` y `clippy`.
- **Calidad**: TypeScript `strict`; ESLint u oxlint + Prettier; `cargo clippy -D warnings`; pruebas con Vitest y `cargo test`.
- **Git**: Conventional Commits; ramas cortas; CI obligatorio en PR; releases etiquetados (`v0.x`).
- **CI/CD**: GitHub Actions con matriz `ubuntu-22.04/24.04`, `macos-latest`, `windows-latest`: lint, tests, build de la app y empaquetado (`.deb`/`.AppImage`, `.dmg`, `.msi`/`.exe`). `tauri-action` para releases y updater propio.
- **Firma**: macOS requiere Developer ID + notarización para distribuir sin fricción; Windows requiere certificado de firma para evitar SmartScreen. En desarrollo se usan builds sin firma documentadas.
- **Modelos y assets**: se descargan bajo demanda con SHA-256 y licencia mostrada; nunca en el repo.

## 6. Matriz de licencias (resumen)

| Componente | Licencia | Implicancia |
| --- | --- | --- |
| Tauri, React, Vite, Zustand, cpal, rubato, Signalsmith Stretch, OxiSynth/rustysynth | MIT / Apache-2.0 | Compatibles con proyectos abiertos o propietarios |
| alphaTab 1.9 | **MPL-2.0** | Copyleft a nivel de archivo: se puede usar en proyectos abiertos o propietarios manteniendo disponibles las modificaciones a los archivos de alphaTab. Compatible con GPLv3 |
| symphonia | MPL-2.0 | Igual que alphaTab |
| Rubber Band | GPLv2 o comercial | **Descartado** para evitar copyleft/comercial; se usa Signalsmith Stretch (MIT) |
| **ASIO SDK** | GPLv3 **o** licencia propietaria Steinberg (desde oct 2025) | Solo se habilita en builds GPLv3 o con licencia propietaria. WASAPI queda como predeterminado |
| **Pesos Demucs (htdemucs_6s)** | Código MIT; **pesos solo para fines científicos** según el maintainer (issue #327) | No empaquetar en distribución comercial; descarga opcional para uso personal/no comercial |
| **BS-RoFormer SW** | Sin licencia declarada | Descarga opcional con aviso; revisar antes de cualquier distribución |
| **Mel-RoFormer Guitar** | Sin licencia declarada | Ídem |
| **Modelos NAM / IRs / SoundFonts** | Licencias propias de cada modelo/archivo | Se muestran en la app; el usuario aporta o descarga los suyos |
| **Sonidos de ejemplo / fixtures** | Deben ser propios, generados o de dominio público | No incluir tabs o audios con derechos de autor en el repo |
| **API de Songsterr** | Términos de servicio + `ai.txt` (actualizado 2026-12-17) | Solo búsqueda y enlace; sin scraping de tabs crudos ni automatización de funciones Plus |

### Licencia del proyecto: recomendación

| Opción | Consecuencia |
| --- | --- |
| **GPL-3.0-or-later** (recomendada) | Permite usar ASIO legalmente vía su licencia GPLv3, encaja con alphaTab MPL-2.0 y con el espíritu del proyecto. Cualquier distribución derivada debe seguir siendo GPLv3. No impide uso personal, ni cobrar por copias/soporte, ni publicar el código |
| **MIT / Apache-2.0** | Más permisiva, pero ASIO requeriría una licencia propietaria de Steinberg o quedarse solo con WASAPI; alphaTab sigue siendo MPL-2.0 (compatible) |

> Explicación sin jerga y preguntas frecuentes: [`08-licencias-en-simple.md`](08-licencias-en-simple.md). Decisión final pendiente de confirmación del autor; se recomienda GPLv3 antes del primer release público. (No es asesoría legal.)

## 7. Dependencias que se validan en la Fase 0 (spikes)

1. `cpal` duplex (entrada + salida) a 48 kHz / 128 muestras en los 3 SO, incluyendo *hot-plug* de una interfaz USB.
2. alphaTab 1.9 renderizando un fixture con guitarra + bajo + batería dentro del WebView de Tauri (WebKitGTK en Linux incluido) y siguiendo un transporte externo.
3. `signalsmith-stretch` sobre stems a 0.5×–1.5× sin artefactos molestos y con CPU aceptable.
4. OxiSynth/rustysynth alimentado por MIDI exportado de alphaTab, con mute/solo por pista y latencia imperceptible.
5. Worker Python/ONNX con `htdemucs_6s` (y opcionalmente BS-RoFormer): tiempo real aproximado en el hardware objetivo, consumo de RAM y calidad al quitar la guitarra.
6. Presupuesto de latencia y compensación: guitarra → FX → mezcla con latencia ida y vuelta medida y estable.
