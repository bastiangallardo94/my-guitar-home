# My Guitar Home

App de escritorio **cross-OS (Linux · macOS · Windows)** para buscar y aprender tabs de **guitarra, bajo y batería**, reproducir la canción, **quitar la guitarra** para tocar encima y conectar tu guitarra a una **cadena de efectos digitales propia** que suene junto con la música.

> **Estado: fase de planificación (diciembre 2026).** Este repositorio contiene la arquitectura, el stack propuesto, el modelo de datos, el plan de implementación, la investigación técnica, el sistema de temas de pedales y un **prototipo HTML interactivo** para validar el diseño. Todavía no hay código de la aplicación.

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
2. **Biblioteca** → «Practicar» en *Luces de Neón* → cambia entre Guitarra / Bajo / Batería (son tabs distintas) → Play, bucle, velocidad → prueba «Sin guitarra» y la fuente «Tab (MIDI)».
3. **Práctica** → abre «Río de Barro» (sin audio) o «Pulso» (con audio, sin stems). Si la fuente quedó en «Tab (MIDI)», cambia a **Stems** en el panel Mezcla → «Añadir audio» (Río) → «Separar pistas» (la demo tarda unos segundos; también puedes probar «Cancelar») → cuando termina, prueba «Sin guitarra».
4. **Guitarra** → prueba los **temas de pedales** (Grunge 91, 8-bit, Bleach) en el selector *Tema*; edita parámetros, activa/desactiva pedales, **reordena arrastrando desde la agarradera (⠿) o con las flechas ← →**, añade un efecto desde el diálogo (Fuzz en Grunge, Bitcrusher en 8-bit) y carga presets temáticos («Garaje 91», «Arcade 8-bit», «Bleach 89»).
5. **Ajustes** → cambia buffer/frecuencia y mira la latencia estimada; cambia el modelo de stems; prueba tema claro/oscuro; «Borrar caché de stems»; «Repetir configuración inicial» abre el onboarding.
6. Prueba el **modo oscuro** (botón de luna en la barra lateral o Ajustes → Apariencia), los estados vacíos, filtros sin resultados y las confirmaciones de borrado.

## Documentación

| Documento | Contenido |
| --- | --- |
| [`docs/01-arquitectura.md`](docs/01-arquitectura.md) | Visión, principios, decisión de motor de audio nativo, componentes, flujos, latencia, seguridad, riesgos y ADR |
| [`docs/02-stack-tecnologico.md`](docs/02-stack-tecnologico.md) | Lenguajes, librerías con versiones y licencias, hosts de audio por SO, estructura del repo, CI/CD |
| [`docs/03-flujos-y-ui.md`](docs/03-flujos-y-ui.md) | Sistema de diseño «Grunge 91», pantallas y estados, atajos, accesibilidad y lista de preguntas a validar |
| [`docs/04-modelo-datos-y-almacenamiento.md`](docs/04-modelo-datos-y-almacenamiento.md) | Carpetas locales, esquema SQLite, tipos de dominio, registro de modelos, protocolo del worker e IPC |
| [`docs/05-plan-de-implementacion.md`](docs/05-plan-de-implementacion.md) | Fases, spikes con criterios de éxito, hitos, pruebas, CI/CD, riesgos y Definition of Done |
| [`docs/06-investigacion-fuentes.md`](docs/06-investigacion-fuentes.md) | Hallazgos y enlaces de la investigación (alphaTab, Songsterr, stems, Tauri/Electron, audio nativo, guías web) |
| [`docs/07-temas-de-pedales.md`](docs/07-temas-de-pedales.md) | Sistema de temas de pedales: piel visual + pack funcional, `theme.json`, guía para crear temas, 8-bit, Grunge 91 y Bleach |
| [`docs/08-licencias-en-simple.md`](docs/08-licencias-en-simple.md) | Explicación sin jerga de licencias (MIT, MPL, GPL, modelos, contenido) y recomendación para el proyecto |
| [`design/README.md`](design/README.md) | Guía breve del prototipo: mapa de pantallas, temas, cómo está construido y qué mirar |

## La propuesta en una tabla

| Aspecto | Decisión |
| --- | --- |
| Shell de escritorio | **Tauri 2** (Rust) + **React 19 + TypeScript + Vite**; compuerta en Fase 0 por WebKitGTK en Linux (plan B: Electron reutilizando UI y motor) |
| Render y modelo de tabs | **alphaTab 1.9** (MPL-2.0): Guitar Pro 3–8, MusicXML/MXL, Capella, alphaTex; tablatura de guitarra, bajo y percusión; cursor y sincronización con medio externo |
| Motor de audio | **Rust + CPAL** en el backend: salida y entrada, transporte por muestras, stems con time-stretch (**Signalsmith Stretch**, MIT), síntesis SoundFont (**OxiSynth/rustysynth**), cadena FX y mezclador |
| Separación de stems | **Sidecar** con protocolo JSON por stdio; Python/PyTorch/ONNX en el MVP, binario nativo ggml/C++ después; modelos descargados bajo demanda con licencia visible (`htdemucs_6s` Equilibrado, BS-RoFormer SW Máxima calidad, Mel-RoFormer Guitar 2 stems) |
| Búsqueda de tabs | Biblioteca local (SQLite FTS5) + importación de archivos + **API pública de búsqueda de Songsterr** solo como catálogo con enlace a su web; sin scraping de tabs ni automatización de su reproductor |
| Efectos de guitarra | DSP propio en **Rust** (gate, compresor, overdrive, distorsión, EQ, chorus, delay, reverb, Fuzz, Bitcrusher) + **NAM** puro Rust para amplificadores + **IR** para gabinetes; presets JSON; plugins de terceros recién en Fase 4 |
| Temas de pedales | Paquetes de **piel visual + pack funcional**: tema activo cambia la estética de la cadena y añade efectos firma y presets (Grunge 91 → Fuzz + «Garaje 91»; 8-bit → Bitcrusher + «Arcade 8-bit»; Bleach → «Bleach 89»). Declarativos (JSON + SVG + presets), sin código ejecutable |
| Estética de la app | **Grunge 91**: papel envejecido, tinta negra, amarillo, azul piscina, naranja óxido y verde flannel, inspirada en el grunge de Seattle; tipografías Anton + Inter + Fraunces + JetBrains Mono (+ Silkscreen para el tema 8-bit), con modo claro y oscuro |
| Almacenamiento | 100 % local: SQLite + archivos (`tabs/`, `audio/`, `stems/`, `models/`, `presets/`, `themes/`) |
| Entorno objetivo inicial | **Linux** (PipeWire/ALSA) + interfaz **Focusrite Scarlett 2i2**; CI y builds para Linux, macOS y Windows |
| Licencia del proyecto | **Recomendada: GPL-3.0-or-later** (abierta y gratuita; habilita ASIO por su licencia GPLv3). Alternativa MIT/Apache-2.0 (requiere licencia propietaria para ASIO). Explicación en [`docs/08-licencias-en-simple.md`](docs/08-licencias-en-simple.md) |

## Preguntas para seguir validando el diseño

1. ¿La dirección visual **grunge / inspirada en Nirvana** (paleta, Anton para titulares, sellos, sombras duras, modo oscuro) va por buen camino? ¿Más limpia, más cruda o así está bien?
2. ¿Los **temas de pedales** (Grunge 91, 8-bit, Bleach) se entienden y gustan? ¿Qué otros temas te gustaría ver (p. ej. válvulas/madera, synthwave, cassette ochentero)?
3. ¿El **arrastre desde la agarradera + flechas** se siente bien? ¿Haría falta arrastrar también desde cualquier parte de la tarjeta?
4. ¿Los efectos firma (Fuzz para Grunge, Bitcrusher para 8-bit) y los presets temáticos son los adecuados?
5. ¿Qué nombre y conceptos quieres para los temas antes de publicar (evitando marcas registradas en releases públicos)?

## Notas

- Todos los nombres de canciones, artistas, tabs y datos del prototipo son ficticios y solo ilustran la interfaz; los tabs y audios de ejemplo son originales/generados.
- Las fuentes de `design/fonts/` son Inter, Fraunces, JetBrains Mono, Anton y Silkscreen (SIL Open Font License).
- Las versiones y licencias de librerías citadas corresponden a la investigación de diciembre de 2026 y se re-verifican al iniciar la implementación (ver `docs/06-investigacion-fuentes.md`).
- Estado de licencias y modelos: ver [`docs/08-licencias-en-simple.md`](docs/08-licencias-en-simple.md); temas de pedales: ver [`docs/07-temas-de-pedales.md`](docs/07-temas-de-pedales.md).
