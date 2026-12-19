# 03 · Flujos, pantallas y sistema de diseño

> El prototipo visual e interactivo de esta especificación está en [`design/prototipo.html`](../design/prototipo.html) y publicado online en <https://bastiangallardo94.github.io/my-guitar-home/>. Es un mockup de alta fidelidad, sin dependencias externas ni backend: los datos son de ejemplo y el audio no suena.

## 1. Principios de experiencia

1. **Limpieza ante todo.** Una sola acción primaria por pantalla, jerarquía tipográfica clara, espacio en blanco generoso y nada de cromado innecesario alrededor del contenido.
2. **La tab es el centro.** `Buscar`, `Biblioteca`, `Práctica` y `Guitarra` son flujos separados, pero todos convergen en la canción de la biblioteca y en su espacio de práctica.
3. **La práctica no se interrumpe.** Bucle, velocidad, metrónomo, mezcla de stems, preset de guitarra, medidor de entrada y ajustes rápidos del pedalboard (en un modal) se controlan desde `Práctica`; ir al pedalboard completo es una acción explícita y al volver se conserva la posición.
4. **Estado siempre visible.** Qué canción está activa, qué fuente suena (stems o MIDI), qué stem está silenciado, qué dispositivo de audio está conectado y cuál es la latencia.
5. **Mensajes honestos.** Las acciones pesadas muestran progreso, se pueden cancelar y explican qué está pasando; las destructivas piden confirmación; lo que es demo o viene de terceros se etiqueta.

## 2. Arquitectura de información

```
My Guitar Home
├── Buscar           catálogo (Songsterr) + biblioteca local, filtros y resultados
├── Biblioteca       canciones guardadas, estado de audio/stems, progreso
├── Práctica         visor de tab (alphaTab) + mapa de canción + transporte + mezcla + tarjeta de guitarra
├── Guitarra         pedalboard, inspector de efecto, afinador, estado del dispositivo
└── Ajustes          audio, separación de stems, fuentes, apariencia, acerca de
```

- **Barra superior (navbar) fija, sin sidebar:** marca, navegación principal (`Buscar · Biblioteca · Práctica · Guitarra`), chip "Ahora en práctica" (canción activa + progreso), chip del dispositivo de audio (latencia) y botones de ayuda (onboarding), tema y ajustes (engranaje). En pantallas angostas se ocultan los chips informativos y la navegación pasa a scroll horizontal; la tablatura ocupa todo el ancho disponible.
- **Rutas por hash** (`#buscar`, `#biblioteca`, `#practica`, `#guitarra`, `#ajustes`) para que cada pantalla sea enlazable y recargable.
- **Diálogos** (nativos `<dialog>`): Importar tab, confirmación de borrado / limpiar caché, onboarding, "Añadir efecto" y **Pedalboard rápido** (edición rápida del rig desde Práctica).
- **Notificaciones** no críticas: toasts persistentes con botón de cerrar, además de una región viva para lectores de pantalla.

## 3. Sistema de diseño

### Paleta «Grunge 91» (tokens)

Inspirada en el **grunge de Seattle** de finales de los 80 y los 90: papel envejecido, tinta negra, amarillo de calcomanía, azul piscina, naranja óxido y verde flannel. El modo oscuro invierte el papel por tinta y usa el amarillo también para sellos y pestañas activas.

| Token | Claro | Oscuro | Uso |
| --- | --- | --- | --- |
| `--bg` | `#efe8da` | `#121110` | Fondo con textura sutil de papel (ruido SVG) |
| `--surface` | `#faf6ec` | `#1b1917` | Tarjetas y paneles |
| `--surface-2` | `#e9e1d1` | `#25211d` | Controles, pistas, hover suave |
| `--border` / `--border-strong` | `#d3c8b5` / `#2a2520` | `#38322b` / `#6e6355` | Bordes suaves / contornos de tinta |
| `--text` / `--text-2` / `--text-3` | `#171411` / `#554d43` / `#776c5e` | `#f3ecdd` / `#c9beaf` / `#a19586` | Texto principal, secundario y ayudas (AA) |
| `--accent-solid` / `--accent-ink` | `#f2c230` / `#171411` | `#f2c230` / `#171411` | Botón primario, pestañas activas, cursor del tab |
| `--accent-soft` / `--accent-text` | `#f8e6ab` / `#6b4900` | `#3a2f12` / `#f6ce4a` | Selecciones suaves, chips |
| `--teal-solid` / `--teal-soft` / `--teal-text` | `#3e6f62` / `#d9e8e1` / `#284f44` | `#7fb7a6` / `#142f29` / `#a6dacb` | Señal de audio, stems listos, éxito |
| `--blue-solid` / `--blue-soft` / `--blue-text` | `#2f7fa6` / `#d6eaf3` / `#1b5574` | `#5fb0d4` / `#15303f` / `#9ad4ee` | Avisos informativos y foco del buscador |
| `--slider-fill` | `#c9511f` | `#f2c230` | Relleno de sliders, progreso y barras (naranja en claro por contraste; amarillo en oscuro) |
| `--danger-solid` / `--danger-soft` / `--danger-text` | `#b02a20` / `#f5dbd5` / `#8c1d15` | `#d9433a` / `#3b1f1b` / `#f6a9a2` | Borrar, errores |
| `--focus` | `#1d6a91` | `#7cc6e8` | Anillo de foco (`:focus-visible`, 3 px, offset 2 px) |
| `--hard-shadow` / `--pedal-ink` / `--stamp-bg` / `--stamp-ink` | `#1d1a16` / `#1d1a16` / `#171411` / `#f7f1e3` | `#000` / `#e6dbc7` / `#f2c230` / `#171411` | Sombras duras, contornos de pedal, sellos y toasts |

### Tipografía y forma

- **Anton** (display, un solo peso): titulares en mayúsculas, encabezados de tarjeta, nombres de pedal en Grunge, cifras grandes.
- **Fraunces** (serif editorial): títulos de canciones y resultados del buscador.
- **Inter** (variable): interfaz, textos, controles y descripciones.
- **JetBrains Mono** (variable): etiquetas de sección, números de tablatura, tiempos, chips de formato y valores de parámetros.
- **Silkscreen** (pixel, solo dentro de los pedales con tema Chip 8): nombres, etiquetas y valores.
- **Estilo «más crudo»:** grano de papel y trama de puntos de semitonos en el fondo, contornos de tinta de 1,5–2 px en **todas** las tarjetas con sombra dura de 2–4 px, titulares con sombra amarilla desplazada (efecto de impresión desalineada), eyebrows con forma de etiqueta recortada, cinta adhesiva sobre el aviso del catálogo, botones con borde de 2 px y sombra de 3 px, rayado en pedales en bypass, scanlines y pixel art en Chip 8, fotocopia en Fotocopia. Los textos y controles mantienen contraste AA y legibilidad.
- Tema claro y oscuro con el mismo sistema de tokens; por defecto sigue al sistema operativo y se puede forzar en `Ajustes → Apariencia` o con el botón de la barra superior.
- Iconografía: SVG en línea, trazo 1,8 px, 24×24; decorativos con `aria-hidden="true"`.

### Componentes base

`Button` (primario amarillo, secundario, fantasma, peligro; todos con foco visible), `IconButton`, `SegmentedControl`, `Chip`, `Sello/Eyebrow` (etiqueta tipo estampilla ligeramente rotada), `Card`, `Field`/`Select`, `Range` (input nativo estilizado con relleno y foco visible), `Switch` (checkbox nativo con `role="switch"`), `Dialog` (nativo, `form method="dialog"`), `Toast`, `Meter`, `Knob`, `SongCover` (portada generada con iniciales, degradado y trama de semitonos), `Pedal` (tarjeta temática con agarradera de arrastre), `TrackTabs`.

Los pedales tienen su propio sistema de temas (piel visual + pack funcional): ver [`07-temas-de-pedales.md`](07-temas-de-pedales.md).

## 4. Pantallas

### 4.1 Buscar (`#buscar`)

**Objetivo:** encontrar una canción por título/artista, ver qué instrumentos y dificultad tiene, y decidir cómo llevarla a la práctica (abrir si ya está en la biblioteca, importar archivo o abrir la ficha en Songsterr).

- **Cabecera:** eyebrow `EXPLORAR`, `h1` "Buscar tabs", subtítulo con la propuesta de valor.
- **Panel de búsqueda:** `<search>` con input grande (`type="search"`, atajo `/`), filtros de instrumento (`Todos`, `Guitarra`, `Bajo`, `Batería`) como botones segmentados, select de dificultad (`Todas`, `Fácil 1–2`, `Intermedia 3–5`, `Difícil 6–8`), select de origen (`Todo`, `Mi biblioteca`, `Catálogo`).
- **Resultados** (lista): portada, título/artista, chips de instrumentos, dificultad, afinación, badge de origen y acciones:
  - Biblioteca local → **Practicar** (abre `Práctica` con esa canción).
  - Catálogo → **Ver en Songsterr** (enlace externo en la app real) y **Tengo el archivo…** (abre el diálogo de importación con título/artista precargados).
- **Columna lateral:** zona de arrastre **"Importar una tab"** (`.gp .gp3–.gp8`, `.musicxml/.mxl`, `.capx`, `.alphatex`), botón "Elegir archivo…" y nota de privacidad ("tus archivos se quedan en tu computador").
- **Estados:** cargando (skeleton), sin resultados (con botón "Limpiar filtros"), error de red (aviso con reintento; los resultados locales siguen visibles), resultados (contador anunciado con `aria-live="polite"`).
- **Aviso de fuentes:** banner informativo que explica que el catálogo se usa para buscar y enlazar a Songsterr y que para practicar dentro de la app hay que importar el tab o usar la biblioteca. En el prototipo los datos son ficticios y se rotula como demo.

### 4.2 Biblioteca (`#biblioteca`)

**Objetivo:** ver y administrar las canciones guardadas y entrar a practicar.

- **Cabecera:** `TU MÚSICA` · "Biblioteca" + botón primario **Importar tab**.
- **Resumen:** 4 tarjetas compactas (canciones, con audio, con stems listos, tiempo practicado).
- **Filtros:** segmentado (`Todas`, `Con stems`, `Solo tab`, `Por practicar`), búsqueda local y select de orden.
- **Tarjetas de canción:** portada con badge de estado (`Stems listos` verde, `Separando…` naranja con progreso, `Solo tab` neutro), título, artista, chips de instrumentos, dificultad, barra de progreso ("Progreso 68% · Coro"), última práctica y acciones **Practicar** + **Eliminar** (icono con nombre accesible).
- **Borrado:** diálogo de confirmación con el nombre de la canción, explicando que se borran tab, audio vinculado y stems generados (el archivo original no se toca), con "Cancelar" enfocado por defecto y "Eliminar" en estilo peligro.
- **Estados:** vacío (invita a buscar o importar), filtro sin resultados (limpiar filtros).

### 4.3 Práctica (`#practica`) — pantalla central

**Objetivo:** estudiar la tab y tocar encima de la canción sin salir de esta pantalla.

```
┌──────────────────────────────────────────────────────────────────────────────────┐
│ ← Biblioteca   [cover] Luces de Neón · Los Autopistas     [Abrir pedalboard]     │
│ Pistas:  (● Guitarra · E standard)  ( Bajo )  ( Batería )                        │
├───────────────────────────────────────────────┬──────────────────────────────────┤
│ [Intro] [Verso] [Coro] [Puente]   Verso·C5    │  MEZCLA                 [Stems|MIDI]│
│ ┌───────────────────────────────────────────┐ │  Fuente: Stems · htdemucs_6s     │
│ │  Verso   C                 Am             │ │  (Canción completa)(Sin guitarra)│
│ │  e ───3────0──────────────────────────────│ │  (Solo guitarra)  Mezcla personal│
│ │  B ───────────────────────────────────────│ │  Voces   [M][S] ────●──── 80     │
│ │  ...                                      │ │  Batería [M][S] ─────●─── 80     │
│ │  (cursor resalta la columna actual)       │ │  Bajo    [M][S] ────●──── 80     │
│ │  ▓                                         │ │  Guitarra[M][S] ───────── 0      │
│ │  Puente                                   │ │  Guitarra fuera — suena tu guitarra│
│ └───────────────────────────────────────────┘ │  [Exportar backing (WAV)]        │
│  ▶  ■  ↻  00:03.2 / 00:16.2  ▬▬▬▬▬▬▬▬▬○────   ├──────────────────────────────────┤
│  Velocidad ───●─── 0.80× · 94 BPM   [Metrón.] │  TU GUITARRA        ● Conectada   │
│                                               │  Scarlett 2i2 USB · Canal 1      │
│                                               │  ▮▮▮▮▮▮▯▯▯▯ (medidor de entrada)  │
│                                               │  Preset: [Crunch (Mi rig) ▾]     │
│                                               │  [Abrir pedalboard]              │
└───────────────────────────────────────────────┴──────────────────────────────────┘
```

**Cabecera:** enlace "Biblioteca", portada, `h1` con título y artista + origen (`.gp` / Songsterr importado / etc.), botón **"Abrir pedalboard"** que abre el **modal de pedalboard rápido** (ver 4.5). Debajo, selector de pista: una pestaña por pista del tab con su instrumento y afinación (`Guitarra eléctrica · E standard`, `Bajo · E standard 4c`, `Batería · Percusión`); cambiar de pista cambia el contenido del visor (6 cuerdas, 4 cuerdas, 5 líneas de percusión).

**Columna principal:**

1. **Mapa de canción:** botones de sección (`Intro`, `Verso`, `Coro`, `Puente`, …) con su rango de compases; la sección activa se resalta y hacer clic salta a su inicio.
2. **Visor de tab (alphaTab en la app real):** sistemas de 2 compases con cifras de acorde, números de compás, etiquetas de cuerdas, notas y cursor vertical que sigue la reproducción. Es la única zona con scroll interno (`scrollbar-gutter: stable`) y desplaza suavemente la sección activa. En el prototipo se dibuja una tablatura de ejemplo generada con CSS Grid y el cursor con `requestAnimationFrame`.
3. **Barra de transporte:**
   - Play/Pausa (botón circular primario), Detener, Bucle (activo/inactivo, con etiqueta "Bucle: sección actual").
   - Tiempo actual / total en mono + barra de progreso nativa (`input[type=range]`, etiqueta "Posición de reproducción") con `aria-valuetext` en compases.
   - Velocidad: slider 0.50×–1.25× (paso 0.05) con lectura "0.80×" y BPM resultante; Metrónomo (toggle). `count-in` y `loop de compases A–B` están planificados como controles de la barra; en el prototipo se omiten para no saturarla.

**Panel derecho — Mezcla:**

- **Selector de fuente:** `Stems` (audio separado de la canción) o `Tab (MIDI)` (síntesis SoundFont de las pistas del tab). Al cambiar de canción: si hay stems listos se usa `Stems`; si no, `Tab (MIDI)`.
- **Modo Stems:**
  - Línea de estado: "Separado en este equipo · htdemucs_6s" con puntito verde, o el flujo para obtener stems.
  - Modos rápidos: **Canción completa**, **Sin guitarra**, **Solo guitarra**; al tocar M/S manualmente pasa a "Mezcla personalizada".
  - Filas por stem: `Voces`, `Batería`, `Bajo`, `Guitarra`, `Piano`, `Otros`; cada una con botones M (silenciar) y S (solo) con `aria-pressed`, slider de volumen y estado visual de silenciada/solista. La fila de guitarra silenciada muestra "Fuera — suena tu guitarra" cuando hay entrada conectada.
  - Sin audio vinculado: estado vacío con **Añadir audio** (MP3, FLAC, WAV, OGG, M4A). Con audio pero sin stems: tarjeta "Separar pistas" con el modelo activo, tiempo estimado y botón **Separar pistas**. Durante el trabajo: `<progress>` nativo, porcentaje, tiempo transcurrido y **Cancelar**; al terminar, toast y mezcla disponible.
  - Botón secundario "Exportar backing (WAV)" (fase posterior; en el prototipo muestra un toast demo).
- **Modo Tab (MIDI):** nota explicando que suena la síntesis del tab con SoundFont, y filas por pista del tab (Guitarra, Bajo, Batería…) con M/S y volumen.

**Panel derecho — Tu guitarra:**

- Estado de conexión (punto verde + "Conectada" / vacío "Conecta tu guitarra").
- Dispositivo y canal ("Scarlett 2i2 USB · Canal 1"), medidor de nivel animado, select de preset activo (Clean, Crunch (Mi rig), Lead, Ambient, Riff Crudo, Arcade 8-bit, Crudo B/N), botón **Abrir pedalboard** (abre el modal rápido) y lectura de latencia ida y vuelta.

**Estados:** sin canción activa (invita a ir a Biblioteca), tab sin audio, stems en cola, stems procesando, stems listos, guitarra desconectada, error de carga de tab.

### 4.4 Guitarra (`#guitarra`) — Rig / pedalboard (página completa)

**Objetivo:** conectar la guitarra, ver la señal y construir/ajustar la cadena de efectos propia. Es la página para los cambios **complejos** (añadir/quitar efectos, arrastrar para reordenar, inspector completo, afinador, dispositivo); los ajustes rápidos del rig actual se hacen en el modal de 4.5 sin salir de `Práctica`.

- **Cabecera:** `ESTUDIO` · "Tu guitarra"; acciones: select de preset, **Guardar preset** y **Añadir efecto** (primario).
- **Tira de dispositivo:** Entrada (`Scarlett 2i2 USB · Canal 1`), Salida (`Auriculares`), Buffer (`128 muestras · 48 kHz`), Latencia (`6.8 ms ida y vuelta`), CPU (`12 %`); botón "Cambiar dispositivo" que lleva a Ajustes. Los valores de buffer/frecuencia/latencia se actualizan según Ajustes.
- **Cadena (columna izquierda):** contenedor horizontal desplazable con bloques `IN` y `OUT` en los extremos y tarjetas de pedal entre ellos:
  - **Selector de tema de pedales** en la cabecera de la tarjeta: **Garaje 91** (por defecto), **Chip 8**, **Fotocopia**, con una línea de descripción que se actualiza. Cambiar de tema cambia la piel de la cadena, filtra el catálogo de efectos firma del tema y **no** toca la cadena actual del usuario. Ver [`07-temas-de-pedales.md`](07-temas-de-pedales.md).
  - Cabecera del pedal: categoría + switch accesible (`role="switch"`), nombre (botón que selecciona el pedal para el inspector, `aria-pressed`), descripción corta. En Chip 8, el texto pasa a tipografía pixel y el subtítulo se reemplaza por un sprite 8×8 por tipo de efecto.
  - Dos perillas de solo lectura con los dos primeros parámetros y su valor.
  - **Reordenar de dos formas:** (1) arrastrando desde la **agarradera** `⠿` (esquina inferior izquierda) con indicador de inserción antes/después y auto-scroll cerca de los bordes; (2) con los botones **mover a la izquierda / derecha** con nombres accesibles ("Mover Overdrive a la izquierda"), deshabilitados en los extremos. Ambas mueven el nodo existente del DOM (orden visual = orden de teclado = orden de audio) y anuncian la nueva posición.
  - Pedal en bypass: rayado + atenuado con texto "En bypass". Seleccionado: borde de acento y sombra dura.
  - Tarjeta `IN`/`OUT` también se adapta al tema activo.
- **Inspector (columna derecha):** ilustración grande del pedal seleccionado (SVG en Garaje 91/Fotocopia; sprite pixelado en Chip 8), nombre del efecto, categoría y descripción; chip «Exclusivo de …» si es un efecto firma; switch sincronizado; lista de parámetros con slider nativo, valor y unidad (se aplican en tiempo real); botón "Quitar efecto" (y "Reiniciar valores" en la app real). Sin selección: ayuda breve ("Ajusta tu sonido").
- **Afinador (debajo del inspector):** nota detectada (p. ej. `E2`), desviación en cents (`+3 ¢`) y aguja/medidor. Solo lectura.
- **Diálogo Añadir efecto:** catálogo de efectos base (Noise Gate, Compresor, Overdrive, Distortion, EQ 3 bandas, Chorus, Delay, Reverb, Amp (NAM), Cabinet (IR)) **más los efectos firma del tema activo**: `Fuzz` en Garaje 91 y `Bitcrusher` en Chip 8; los firma se etiquetan como «Firma de …». Al añadir se cierra, se agrega al final, se selecciona y se anuncia.
- **Presets:** Clean, Crunch (Mi rig) — predeterminado, Lead, Ambient + presets temáticos: **Riff Crudo** (Garaje 91, con Fuzz), **Arcade 8-bit** (Chip 8, con Bitcrusher), **Crudo B/N** (Fotocopia). Elegir un preset temático activa su tema; cambiar de preset reemplaza la cadena (los ids se regeneran). Guardar muestra un toast de confirmación (en la app real abre un diálogo para nombrar/actualizar).
- **Estados:** cadena vacía, guitarra desconectada (la cadena se puede editar igual; se muestra aviso y CTA a Ajustes), CPU alta (chip de advertencia), efecto con modelo no instalado.

### 4.5 Pedalboard rápido (`<dialog>` desde Práctica)

**Objetivo:** abrir y modificar el pedalboard **actual** sin salir de `Práctica`; si se necesita algo más complejo, se abre la página `Guitarra`.

- **Disparadores:** botón "Abrir pedalboard" de la cabecera de `Práctica` y de la tarjeta "Tu guitarra" (`aria-haspopup="dialog"`).
- **Contenido del modal (ancho, ~980 px):**
  - Toolbar: selector de **Preset** y de **Tema** (mismos valores que en la página) + nota de que los cambios se aplican en tiempo real.
  - Columna izquierda: **cadena actual** como lista de filas (interruptor on/off, nombre del pedal, categoría, resumen de parámetros con sus valores). La fila seleccionada se resalta; pedales en bypass se rayen y tachan. La lista tiene scroll propio.
  - Columna derecha: **inspector del pedal seleccionado** con su switch y sliders de parámetros (mismos rangos y valores que la página).
  - Pie: nota "Los cambios se aplican al instante y se conservan al volver a Práctica", botón **Listo** (cierra) y **Abrir pedalboard completo** (cierra el modal y navega a `Guitarra`).
- **Qué permite:** cambiar preset y tema, activar/desactivar pedales, seleccionar un pedal y editar sus parámetros. **Qué no:** añadir/quitar efectos, arrastrar o reordenar (eso vive en la página completa).
- **Estado compartido:** el modal y la página usan el mismo estado (`pedals`, `selectedPedalId`, preset y tema activos). Al abrir `Guitarra` después del modal, la cadena, el pedal seleccionado y los parámetros reflejan los cambios; al volver a `Práctica` se conserva la posición de reproducción.
- **Accesibilidad:** `<dialog>` modal nativo (foco atrapado, `Esc` y clic en backdrop cierran), foco inicial en el pedal seleccionado, labels explícitos en cada slider y anuncios de cambios en la región viva. Mientras el modal está abierto, los atajos de reproducción (Espacio/L/M) quedan desactivados.

### 4.6 Ajustes (`#ajustes`)

Navegación interna por secciones ancladas + columna de contenido:

1. **Audio:** salida, entrada (canales disponibles), frecuencia de muestreo (44.1/48/96 kHz), tamaño de buffer (64–1024) con **latencia estimada ida y vuelta** calculada en vivo, toggles "Monitoreo de entrada" y "Compensación automática de latencia", botón "Probar audio". Nota sobre hosts nativos por SO y ASIO opcional.
2. **Separación de stems:** tres tarjetas de modelo con radio (Equilibrado · htdemucs_6s; Máxima calidad · BS-RoFormer SW; Solo guitarra · Mel-RoFormer Guitar), mostrando pistas, tiempo estimado, tamaño, licencia y calidad; estado de GPU ("No detectada — se usará CPU"), uso de disco, botón "Borrar caché de stems" (confirmación → elimina los stems generados y actualiza la biblioteca) y "Abrir carpeta de datos".
3. **Tabs y fuentes:** formatos soportados (Guitar Pro 3–8, MusicXML/MXL, Capella, alphaTex), motor (alphaTab 1.9, MPL-2.0), catálogo Songsterr (solo búsqueda + enlace), toggle "Abrir enlaces de Songsterr en el navegador".
4. **Apariencia:** tema (Sistema / Claro / Oscuro) funcional, idioma (Español; preparado para i18n).
5. **Acerca de:** versión "0.0.0 · fase de planificación", privacidad local, resumen de licencias (alphaTab MPL-2.0, Signalsmith Stretch MIT, cpal MIT/Apache, modelos con licencia propia), botón "Repetir configuración inicial".

### 4.7 Diálogos

- **Pedalboard rápido:** ver 4.5.
- **Onboarding (3 pasos):** (1) Bienvenida y las tres capacidades; (2) Conecta tu guitarra: salida, entrada (interfaz USB recomendada vs. micrófono), resumen de latencia estimada; (3) Todo listo: "Importar mi primera tab" o "Buscar una canción". Barra de progreso "Paso 1 de 3", botones Atrás/Siguiente, cierre visible (×), `Esc` funciona. No se muestra automáticamente al cargar el prototipo; se abre desde el botón de ayuda de la barra superior o desde Ajustes.
- **Importar tab:** zona de arrastre + selector de archivo real (`accept` con extensiones de tabs), nombre de archivo elegido, campos Título y Artista editables, resumen de pistas detectadas (simulado), Cancelar / **Añadir a la biblioteca**. Al confirmar se crea una canción nueva en la biblioteca.
- **Confirmación genérica:** título, explicación, Cancelar (foco inicial) y acción (peligro si borra).

## 5. Atajos de teclado

| Atajo | Acción | Contexto |
| --- | --- | --- |
| `/` | Enfocar la búsqueda y ir a Buscar (si no se está escribiendo en un campo) | Global |
| `Espacio` | Reproducir / pausar | Práctica, cuando el foco no está en un control |
| `L` | Activar / desactivar bucle | Práctica |
| `M` | Activar / desactivar metrónomo | Práctica |
| `Esc` | Cerrar diálogos / popovers (nativo) | Diálogos |
| `Tab` / `Shift+Tab` | Navegación secuencial lógica; en la cadena de efectos el orden del DOM coincide con el visual | Global |

## 6. Accesibilidad y movimiento

- Enlace "Saltar al contenido", landmarks (`nav`, `main`, `aside`), un solo `h1` por vista, jerarquía de encabezados sin saltos, listas semánticas.
- Controles nativos (`button`, `a`, `input[type=search/range/checkbox]`, `select`, `dialog`, `details`, `progress`); `aria-pressed` en toggles y segmentados; nombres accesibles en botones de icono; `aria-label`/`<label>` explícitos para sliders y selects.
- Foco visible con `:focus-visible` (outline 3 px, offset 2 px) en todos los elementos interactivos; al cambiar de vista el foco pasa al `h1` de la nueva vista y el título del documento se actualiza.
- Región viva `polite` para contadores de resultados y toasts; los cambios de sección durante la reproducción no se anuncian en cada compás.
- Objetivos táctiles ≥ 24×24 px; contraste de texto AA; no se usa solo color para estados (siempre texto/icono).
- `prefers-reduced-motion`: sin animaciones de cursor, scroll suave ni transiciones; el medidor y el afinador quedan estáticos.
- El prototipo sigue las guías de **Modern Web Guidance** para HTML semántico, layout, accesibilidad, sliders nativos, diálogos, drag/reordenamiento accesible, toasts y navegación.

## 7. Qué validar con el prototipo

1. ¿El estilo **más crudo** (fondo con trama de puntos, contornos de tinta en todas las tarjetas, sombra amarilla desplazada en los titulares, cinta adhesiva en el aviso, botones recortados; modo claro y oscuro) es la dirección correcta? ¿Más crudo todavía o así está bien?
2. ¿La **navbar superior sin sidebar** y el mayor espacio para la tab convencen? ¿Falta «Ajustes» como texto visible o basta el engranaje?
3. ¿El **modal de pedalboard rápido** (preset, tema, on/off por pedal, parámetros del pedal seleccionado) cubre lo que querrías hacer sin salir de Práctica? ¿Qué más debería permitir antes de mandarte a la página completa?
4. En `Práctica`: ¿se distingue bien fuente **Stems vs Tab (MIDI)**, los modos **Sin guitarra / Solo guitarra** y la mezcla manual? ¿El flujo **Añadir audio → Separar pistas → Sin guitarra → tocar encima** es claro?
5. En `Guitarra`: ¿los **temas de pedales** (Garaje 91, Chip 8, Fotocopia) gustan y se entienden como piel + efectos/presets? ¿Qué otros temas faltan?
6. ¿Los nombres **Garaje 91 / Chip 8 / Fotocopia** y los presets **Riff Crudo / Arcade 8-bit / Crudo B/N** te gustan? ¿El reordenar arrastrando desde la agarradera y con flechas se siente bien?
7. ¿Los ajustes de audio (buffer/latencia) y de modelos de stems comunican bien las compensaciones (calidad vs tiempo vs licencia)?
8. ¿Qué sobra o falta antes de pasar a la Fase 0?
