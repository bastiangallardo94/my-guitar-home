# Prototipo de diseño · My Guitar Home

**Online:** <https://bastiangallardo94.github.io/my-guitar-home/> (GitHub Pages, se actualiza al hacer push a `main` con cambios en `design/`).

`prototipo.html` es un mockup interactivo de alta fidelidad de **My Guitar Home** para validar la dirección visual, la navegación, los temas de pedales, el pedalboard rápido y los flujos antes de escribir la aplicación.

`flujos-nux.html` es la página de revisión de los **flujos finales de integración de la pedalera NUX MG-300 MKII**: control MIDI desde la app, backups/presets con verificación, entrada de audio, generación offline con IA, estado de los cues programados, recetas paso a paso y mapa técnico. Se enlaza desde la vista **Guitarra** del prototipo y desde la cabecera de esta página.

`practica-enfoque.html` es el mockup independiente de **Práctica a pantalla completa (Modo Enfoque)** con controles/atajos estilo Songsterr, cursor visible de compás/beat, chip de compás y tiempo, y **botones flotantes rediseñados** (iconos SVG propios, papel con trama, borde de tinta, sombra dura y cinta) que abren los paneles de pedalboard, herramientas, mezcla, fuente, vista y atajos. Se abre directamente en el navegador; alterna con `F` / botón «Pantalla completa» y se enlaza desde la cabecera de Práctica del prototipo. La especificación está en [`docs/10-practica-enfoque.md`](../docs/10-practica-enfoque.md) y los cambios recientes en [`docs/12-reproductor-songsterr.md`](../docs/12-reproductor-songsterr.md).

- **Cómo abrir localmente:** doble clic o `xdg-open design/prototipo.html` (Chrome/Chromium/Edge/Firefox recientes). No necesita servidor ni instalar nada; las fuentes se cargan desde `design/fonts/`. `index.html` redirige a `prototipo.html` conservando el hash (útil para GitHub Pages).
- **Naturaleza:** archivo único con HTML + CSS + JavaScript embebidos, sin dependencias externas. No hay backend ni audio real: el transporte, los medidores, la separación de stems, los temas y los estados se simulan con JavaScript para poder recorrer los flujos.
- **Pantallas:** `#buscar`, `#biblioteca`, `#practica`, `#guitarra`, `#ajustes`. También hay diálogos de importar, confirmación, onboarding, añadir efecto, **biblioteca de amplis** y **pedalboard rápido**.
- **Datos:** canciones, artistas, cifras, tabs, audios e ilustraciones de pedales son ficticios u originales. Songsterr aparece solo como ejemplo del catálogo de búsqueda con enlace externo.

## Dirección visual: «Grunge 91» (más crudo)

Inspirada en el grunge de Seattle de finales de los 80 y los 90, sin usar logos ni arte de terceros:

- **Layout sin sidebar:** barra superior (navbar) con marca, navegación (`Buscar · Biblioteca · Práctica · Guitarra`), chip de canción en práctica, chip del dispositivo de audio y botones de ayuda, tema y ajustes. La tablatura ocupa todo el ancho disponible.
- **Texturas:** grano de papel y trama de puntos de semitonos en el fondo, grano en las portadas, sombra amarilla desplazada en los titulares (efecto de impresión desalineada), etiquetas recortadas tipo cinta para los eyebrows, cinta adhesiva sobre el aviso del catálogo, tarjetas con contorno de tinta y sombra dura, botones con borde grueso y sombra de 3 px.
- **Tipografías:** Anton (titulares), Fraunces (títulos de canciones), Inter (UI), JetBrains Mono (etiquetas y datos técnicos) y Silkscreen (pedales del tema Chip 8). Todas SIL Open Font License, en `design/fonts/`.
- **Modo oscuro:** invierte papel por tinta; el amarillo sigue siendo el acento de botones, pestañas activas y sellos. Se controla desde el botón de luna de la barra superior o desde `Ajustes → Apariencia` (Sistema / Claro / Oscuro).

## Temas de pedales (vista Guitarra)

En la cabecera de la tarjeta **Cadena de efectos** hay un selector **Tema**:

| Tema | Piel visual | Pack funcional |
| --- | --- | --- |
| **Garaje 91** (por defecto) | Papel, tinta, sombras duras, knobs circulares, Anton en los nombres | Añade el efecto **Fuzz** al catálogo y el preset **Riff Crudo** |
| **Chip 8** | Índigo/violeta, tipografía pixel Silkscreen, sprites 8×8 por pedal, perillas tipo barra e interruptores pixel | Añade **Bitcrusher** y el preset **Arcade 8-bit** |
| **Fotocopia** | Fotocopia en blanco y negro (grayscale + tramas + mono) | Añade el preset **Crudo B/N** |

- Cambiar de tema cambia la piel y el catálogo de «Añadir efecto», pero **no** modifica la cadena actual ni los parámetros.
- Elegir un preset temático activa su tema automáticamente.
- Cada pedal muestra una **ilustración SVG original** (`img/pedals/<tipo>.svg`, estilo serigrafía zine, generada con `tools/generate_pedal_art.py`) como recorte de papel en la tarjeta, en grande en el inspector y como miniatura en el diálogo de añadir efecto. Fotocopia la pasa a blanco y negro con el filtro del tema; Chip 8 usa sprites pixelados 8×8 en su lugar.
- El efecto firma aparece marcado como «Firma de …» en el diálogo y como «Exclusivo de …» en el inspector.
- Nombres y criterios para inventar temas nuevos: [`docs/07-temas-de-pedales.md`](../docs/07-temas-de-pedales.md).

## Biblioteca de amplis (20 NAM + IR)

En la cabecera de **Guitarra** (y en el inspector de Amp NAM / Cabinet IR) está el botón **«Amplis (20)»**, que abre un diálogo con:

- Búsqueda por nombre, estilo, descripción o etiqueta y filtros **Todos / Clean / Crunch / Alta ganancia / Lead**.
- Los **20 amplis icónicos** (Fender Twin Reverb, Vox AC15, Marshall JCM900/JCM2000/JVM, Peavey 5150/6505+, EVH 5150 III, Mesa Mark IV, Orange Rockerverb, ENGL Savage, Friedman Dirty Shirley, Laney GH100S, Jet City, Splawn Pro Mod, Magnatone Super 59, Sovtek MIG-50, Ceriatone King Kong, Yerasov Meshuggah y Bugera 333) con su **IR de gabinete emparejado** (2x12 Open, 1x12 Vintage, 4x12 British, 4x12 Closed, 4x12 Modern).
- Cada tarjeta muestra carácter, descripción, etiquetas, licencias del NAM y del IR, y el botón **«Usar ampli + IR»**. Al elegirlo se insertan/actualizan los nodos **Amp NAM** y **Cabinet IR** antes de los efectos de tiempo, se desactivan los Amp/Cab genéricos para no duplicar, se aplica el nivel emparejado y se actualiza el chip `Amp: … · …` de la cadena.
- Créditos: modelos de `NAM_models` (GPL-3.0) e IRs de ToneTinkerer (MIT) y Jester Dyne (CC0), como en la app real.

## Pedales nuevos y presets

El catálogo de efectos del prototipo incluye ya los **20 efectos** de la app:

- Existentes: Noise Gate, Compresor, Overdrive, Distortion, EQ 3 bandas, Chorus, Delay (con **Tono** nuevo), Reverb, Amp · Clean, Cabinet 4x12, Fuzz y Bitcrusher.
- Nuevos: **Tube Screamer**, **Big Muff**, **RAT**, **Phaser**, **Flanger**, **Trémolo**, **Amp NAM** y **Cabinet IR**, con ilustraciones SVG en `design/img/pedals/` y sprites 8×8 para Chip 8.
- Presets nuevos: **Blues Screamer**, **Muro de Fuzz**, **RAT de Metal**, **Swirl Psych** y **Trémolo Surf**, además de los 7 anteriores.

La investigación de cómo se modelan estos pedales está en [`docs/11-pedales-dsp.md`](../docs/11-pedales-dsp.md).

## Pedalboard rápido (modal desde Práctica)

El botón **Abrir pedalboard** de `Práctica` (cabecera y tarjeta «Tu guitarra») ya no cambia de página: abre un **modal** para abrir y modificar el pedalboard actual sin perder la práctica:

- Cambiar preset y tema de pedales.
- Activar/desactivar cualquier pedal.
- Seleccionar un pedal y ajustar sus parámetros en tiempo real.
- Todo comparte estado con la página `Guitarra`: los cambios se conservan al cerrarla.
- Botón **«Abrir pedalboard completo»** (y el enlace `Guitarra` de la navbar) para lo complejo: añadir/quitar efectos, arrastrar para reordenar, inspector completo, afinador y dispositivo.

## Reordenar la cadena (página Guitarra)

Dos formas, ambas anunciadas para lectores de pantalla:

1. **Arrastrar** desde la agarradera `⠿` (esquina inferior izquierda de cada pedal) y soltar antes o después de otro pedal (indicador amarillo de inserción; auto-scroll cerca de los bordes; soltar sobre `IN`/`OUT` mueve al inicio/fin).
2. **Flechas ← →** de cada pedal, con nombres accesibles y deshabilitadas en los extremos. Es la alternativa accesible principal.

En ambos casos se mueve el nodo existente del DOM: el orden visual, el de tabulación y el de la señal son el mismo.

## Mapa de pantallas

| Pantalla | Qué muestra | Interacciones del prototipo |
| --- | --- | --- |
| **Buscar** | Input de búsqueda, filtros por instrumento/dificultad/origen, resultados locales y de catálogo, zona de importación | Búsqueda en vivo, filtros, abrir canción local en Práctica, «Tengo el archivo…» precargado, importar por diálogo/arrastre |
| **Biblioteca** | Resumen, filtros, tarjetas de canciones con estado de audio/stems y progreso | Filtrar, buscar, ordenar, Practicar, Eliminar con confirmación, Importar tab |
| **Práctica** | Selector de pista (guitarra/bajo/batería), mapa de secciones, visor de tablatura ancho con cursor y resaltado del compás activo, chip `Compás · Tiempo`, transporte (play/stop/bucle/seek/velocidad/metrónomo), mezcla de stems o MIDI, tarjeta de guitarra y acceso al mockup de Modo Enfoque | Play/pausa con cursor animado y auto-scroll por línea, doble clic en un sistema para reproducir desde ahí, `,`/`.` ±1 compás, bucle por sección, velocidad, metrónomo, selector de pista, fuente Stems/MIDI, modos «Sin guitarra»/«Solo guitarra»/«Canción completa», M/S/volumen, añadir audio → separar pistas → cancelar, preset, **abrir modal de pedalboard rápido**. En canciones sin stems la fuente inicial es «Tab (MIDI)»: cambia a «Stems» para añadir audio o separar pistas |
| **Guitarra** | Estado del dispositivo, cadena de pedales con selector de tema, chip de ampli activo y `IN`/`OUT`, inspector de parámetros, afinador, presets y biblioteca de amplis | Cambiar tema de pedales, seleccionar pedal, editar parámetros con sliders, bypass (switch), reordenar arrastrando o con flechas, añadir efecto (diálogo filtrado por tema, con los 6 pedales nuevos), **abrir «Amplis (20)»**, buscar/filtrar y cargar un ampli NAM + IR, quitar, cambiar preset, guardar (toast) |
| **Ajustes** | Audio (buffer/frecuencia/latencia), modelos de stems y caché, fuentes de tabs, apariencia, acerca de | Latencia calculada en vivo, elegir modelo, borrar caché con confirmación, tema Sistema/Claro/Oscuro, abrir onboarding |
| **Diálogos** | Onboarding (3 pasos), Importar tab, Confirmación, Añadir efecto, **Pedalboard rápido** | Navegación completa con teclado, cierre con `Esc` y botón visible |

## Detalles de construcción

- **Accesibilidad:** enlace «Saltar al contenido», landmarks (`header`, `nav`, `main`), un `h1` por vista, controles nativos, foco visible, nombres accesibles, regiones vivas para anuncios, estados de arrastre anunciados, `prefers-reduced-motion` respetado.
- **Temas:** claro y oscuro con tokens CSS; el selector de Ajustes y el botón de la barra superior se mantienen sincronizados. Los temas de pedales son independientes del tema claro/oscuro de la app.
- **Atajos:** `/` enfoca Buscar; en Práctica, `Espacio` reproduce/pausa (fuera de controles), `L` alterna bucle, `M` metronomía y `,`/`.` mueven ±1 compás (desactivados mientras hay un diálogo abierto); doble clic en un sistema reproduce desde ahí.
- **Responsive:** barra superior con scroll horizontal de la navegación en pantallas angostas; por debajo de ~1040 px las columnas de Práctica/Guitarra se apilan. El modal rápido pasa a una columna por debajo de 760 px.
- **Guías aplicadas:** Modern Web Guidance (HTML semántico, layout, accesibilidad, sliders, diálogos nativos, toasts con `popover="manual"`, reordenamiento accesible, navegación).

## Qué observar con ojo crítico

1. ¿El estilo **más crudo** transmite lo que buscas? ¿Más crudo todavía o así está bien? ¿El modo oscuro te gusta?
2. ¿La **navbar superior sin sidebar** y el mayor espacio para la tab convencen? ¿Falta «Ajustes» como texto o basta el engranaje?
3. En `Práctica`, ¿el **modal de pedalboard rápido** es suficiente para ajustar el rig actual? ¿Qué más debería incluir antes de mandarte a la página completa?
4. ¿Los nombres **Garaje 91 / Chip 8 / Fotocopia** y los presets **Riff Crudo / Arcade 8-bit / Crudo B/N** te gustan? ¿Quieres proponer otros?
5. ¿Qué efectos firma o temas nuevos te gustaría ver más adelante?

> Recuerda: el prototipo no reproduce sonido. Las tarjetas «Tu guitarra», los medidores, los stems, el transporte y los temas son simulaciones visuales para validar la interfaz.
