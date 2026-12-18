# My Guitar Home

App de escritorio **cross-OS (Linux · macOS · Windows)** para buscar y aprender tabs de **guitarra, bajo y batería**, reproducir la canción, **quitar la guitarra** para tocar encima y conectar tu guitarra a una **cadena de efectos digitales propia** que suene junto con la música.

> **Estado: fase de planificación (diciembre 2026).** Este repositorio contiene la arquitectura, el stack propuesto, el modelo de datos, el plan de implementación, la investigación técnica y un **prototipo HTML interactivo** para validar el diseño. Todavía no hay código de la aplicación.

## Empieza por el prototipo

Abre [`design/prototipo.html`](design/prototipo.html) en un navegador (Chrome/Chromium/Edge/Firefox recientes). Es un solo archivo autocontenido, con datos de ejemplo y sin backend; el audio no suena (el transporte y los medidores son simulados).

```bash
# Linux
xdg-open design/prototipo.html
# o un servidor local si prefieres
python3 -m http.server 8000 -d design
```

Pantallas enlazables por hash: `#buscar`, `#biblioteca`, `#practica`, `#guitarra`, `#ajustes`.

Prueba estos recorridos:

1. **Buscar** → escribe "luna" o filtra por Batería → "Tengo el archivo…" → añade un tab de ejemplo a la biblioteca.
2. **Biblioteca** → "Practicar" en *Luces de Neón* → cambia entre Guitarra / Bajo / Batería (son tabs distintas) → Play, bucle, velocidad → prueba "Sin guitarra" y la fuente "Tab (MIDI)".
3. **Práctica** → abre "Río de Barro" (sin audio) o "Pulso" (con audio, sin stems). Si la fuente quedó en "Tab (MIDI)", cambia a **Stems** en el panel Mezcla → "Añadir audio" (Río) → "Separar pistas" (la demo tarda unos segundos; también puedes probar "Cancelar") → cuando termina, prueba "Sin guitarra".
4. **Guitarra** → selecciona pedales para editar parámetros, cambia el switch, reordena con las flechas, añade un efecto desde el diálogo, cambia de preset.
5. **Ajustes** → cambia buffer/frecuencia y mira la latencia estimada; cambia el modelo de stems; prueba tema claro/oscuro; "Borrar caché de stems"; "Repetir configuración inicial" abre el onboarding.
6. Baja la velocidad del prototipo y revisa los estados vacíos, filtros sin resultados y confirmaciones de borrado.

## Documentación

| Documento | Contenido |
| --- | --- |
| [`docs/01-arquitectura.md`](docs/01-arquitectura.md) | Visión, principios, decisión de motor de audio nativo, componentes, flujos, latencia, seguridad, riesgos y ADR |
| [`docs/02-stack-tecnologico.md`](docs/02-stack-tecnologico.md) | Lenguajes, librerías con versiones y licencias, hosts de audio por SO, estructura del repo, CI/CD y decisión de licencia |
| [`docs/03-flujos-y-ui.md`](docs/03-flujos-y-ui.md) | Sistema de diseño, pantallas y estados, atajos, accesibilidad y lista de preguntas a validar |
| [`docs/04-modelo-datos-y-almacenamiento.md`](docs/04-modelo-datos-y-almacenamiento.md) | Carpetas locales, esquema SQLite, tipos de dominio, registro de modelos, protocolo del worker e IPC |
| [`docs/05-plan-de-implementacion.md`](docs/05-plan-de-implementacion.md) | Fases, spikes con criterios de éxito, hitos, pruebas, CI/CD, riesgos y Definition of Done |
| [`docs/06-investigacion-fuentes.md`](docs/06-investigacion-fuentes.md) | Hallazgos y enlaces de la investigación (alphaTab, Songsterr, stems, Tauri/Electron, audio nativo, guías web) |
| [`design/README.md`](design/README.md) | Guía breve del prototipo: mapa de pantallas, cómo está construido y qué mirar |

## La propuesta en una tabla

| Aspecto | Decisión |
| --- | --- |
| Shell de escritorio | **Tauri 2** (Rust) + **React 19 + TypeScript + Vite**; compuerta en Fase 0 por WebKitGTK en Linux (plan B: Electron reutilizando UI y motor) |
| Render y modelo de tabs | **alphaTab 1.9** (MPL-2.0): Guitar Pro 3–8, MusicXML/MXL, Capella, alphaTex; tablatura de guitarra, bajo y percusión; cursor y sincronización con medio externo |
| Motor de audio | **Rust + CPAL** en el backend: salida y entrada, transporte por muestras, stems con time-stretch (**Signalsmith Stretch**, MIT), síntesis SoundFont (**OxiSynth/rustysynth**), cadena FX y mezclador |
| Separación de stems | **Sidecar** con protocolo JSON por stdio; Python/PyTorch/ONNX en el MVP, binario nativo ggml/C++ después; modelos descargados bajo demanda con licencia visible (`htdemucs_6s` Equilibrado, BS-RoFormer SW Máxima calidad, Mel-RoFormer Guitar 2 stems) |
| Búsqueda de tabs | Biblioteca local (SQLite FTS5) + importación de archivos + **API pública de búsqueda de Songsterr** solo como catálogo con enlace a su web; sin scraping de tabs ni automatización de su reproductor |
| Efectos de guitarra | DSP propio en **Rust** (gate, compresor, overdrive, distorsión, EQ, chorus, delay, reverb) + **NAM** puro Rust para amplificadores + **IR** para gabinetes; presets JSON; plugins de terceros recién en Fase 4 |
| Almacenamiento | 100 % local: SQLite + archivos (`tabs/`, `audio/`, `stems/`, `models/`, `presets/`) |
| Licencia del proyecto | **Abierta**: GPL-3.0-or-later (recomendada; habilita ASIO por su licencia GPLv3) o MIT/Apache-2.0 (requiere licencia propietaria para ASIO) |

## Qué necesito validar antes de programar

1. Dirección visual y navegación (`Buscar · Biblioteca · Práctica · Guitarra · Ajustes`): ¿la tab se siente como el centro?
2. Claridad de los flujos: importar/buscar → practicar → separar stems → "Sin guitarra" → tocar con tu rig.
3. ¿Faltan o sobran efectos en el pedalboard? ¿Qué presets y controles usas en la vida real?
4. Preferencias de producto: licencia (GPLv3 vs permisiva), modelo de stems predeterminado, idioma (Español/English), nombre/branding.
5. Contexto de hardware: SO principal, interfaz de audio, guitarra y si tienes GPU NVIDIA (afecta la velocidad de separación).
6. Decisiones de alcance: ¿vincular YouTube como referencia visual?, ¿grabación/exportación de tu guitarra?, ¿catálogo comunitario?

## Notas

- Todos los nombres de canciones, artistas y datos del prototipo son ficticios y solo ilustran la interfaz; las tabs y audios de ejemplo son originales/generados.
- Las fuentes de `design/fonts/` son Inter, Fraunces y JetBrains Mono (SIL Open Font License).
- Las versiones y licencias de librerías citadas corresponden a la investigación de diciembre de 2026 y se re-verifican al iniciar la implementación (ver `docs/06-investigacion-fuentes.md`).
