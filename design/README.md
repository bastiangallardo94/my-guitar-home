# Prototipo de diseño · My Guitar Home

**Online:** <https://bastiangallardo94.github.io/my-guitar-home/> (GitHub Pages, se actualiza al hacer push a `main` con cambios en `design/`).

`prototipo.html` es un mockup interactivo de alta fidelidad de **My Guitar Home** para validar la dirección visual, la navegación, los temas de pedales y los flujos antes de escribir la aplicación.

- **Cómo abrir localmente:** doble clic o `xdg-open design/prototipo.html` (Chrome/Chromium/Edge/Firefox recientes). No necesita servidor ni instalar nada; las fuentes se cargan desde `design/fonts/`. `index.html` redirige a `prototipo.html` conservando el hash (útil para GitHub Pages).
- **Naturaleza:** archivo único con HTML + CSS + JavaScript embebidos, sin dependencias externas. No hay backend ni audio real: el transporte, los medidores, la separación de stems, los temas y los estados se simulan con JavaScript para poder recorrer los flujos.
- **Pantallas:** `#buscar`, `#biblioteca`, `#practica`, `#guitarra`, `#ajustes`. También hay diálogos de importar, confirmación, onboarding y añadir efecto.
- **Datos:** canciones, artistas, cifras, tabs y audios son ficticios y originales. Songsterr aparece solo como ejemplo del catálogo de búsqueda con enlace externo.

## Dirección visual: «Grunge 91»

Inspirada en el grunge de Seattle de finales de los 80 y los 90 (paleta de papel envejecido, tinta negra, amarillo de calcomanía, azul piscina, naranja óxido y verde flannel), sin usar logos ni arte de terceros.

- **Tipografías:** Anton (titulares), Fraunces (títulos de canciones), Inter (UI), JetBrains Mono (etiquetas y datos técnicos) y Silkscreen (pedales del tema 8-bit). Todas SIL Open Font License, en `design/fonts/`.
- **Recursos:** sellos tipo estampilla para los eyebrows, botones primarios amarillos con borde de tinta y sombra dura, etiquetas `START`/`HOME` como pegatinas, portadas con trama de semitonos, grano de papel sutil en el fondo, tarjetas con contornos y sombras duras.
- **Modo oscuro:** invierte papel por tinta; el amarillo se vuelve el acento de botones, pestañas activas y sellos. Se controla desde el botón de luna de la barra lateral o desde `Ajustes → Apariencia` (Sistema / Claro / Oscuro).

## Temas de pedales (vista Guitarra)

En la cabecera de la tarjeta **Cadena de efectos** hay un selector **Tema**:

| Tema | Piel visual | Pack funcional |
| --- | --- | --- |
| **Grunge 91** (por defecto) | Papel, tinta, sombras duras, knobs circulares, tipografía Anton en los nombres | Añade el efecto **Fuzz** al catálogo y el preset **Garaje 91** |
| **8-bit** | Índigo/violeta, tipografía pixel Silkscreen, sprites 8×8 por pedal, perillas tipo barra e interruptores pixel | Añade **Bitcrusher** y el preset **Arcade 8-bit** |
| **Bleach** | Fotocopia en blanco y negro (grayscale + tramas + mono) | Añade el preset **Bleach 89** |

- Cambiar de tema cambia la piel y el catálogo de «Añadir efecto», pero **no** modifica la cadena actual ni los parámetros.
- Elegir un preset temático activa su tema automáticamente.
- El efecto firma aparece marcado como «Firma de …» en el diálogo y como «Exclusivo de …» en el inspector.
- Detalles del sistema para la app real en [`docs/07-temas-de-pedales.md`](../docs/07-temas-de-pedales.md).

## Reordenar la cadena

Dos formas, ambas anunciadas para lectores de pantalla:

1. **Arrastrar** desde la agarradera `⠿` (esquina inferior izquierda de cada pedal) y soltar antes o después de otro pedal (indicador amarillo de inserción; auto-scroll cerca de los bordes; soltar sobre `IN`/`OUT` mueve al inicio/fin). Alternativa de puntero que no reemplaza al teclado.
2. **Flechas ← →** de cada pedal, con nombres accesibles y deshabilitadas en los extremos. Es la alternativa accesible principal.

En ambos casos se mueve el nodo existente del DOM: el orden visual, el de tabulación y el de la señal son el mismo.

## Mapa de pantallas

| Pantalla | Qué muestra | Interacciones del prototipo |
| --- | --- | --- |
| **Buscar** | Input de búsqueda, filtros por instrumento/dificultad/origen, resultados locales y de catálogo, zona de importación | Búsqueda en vivo, filtros, abrir canción local en Práctica, «Tengo el archivo…» precargado, importar por diálogo/arrastre |
| **Biblioteca** | Resumen, filtros, tarjetas de canciones con estado de audio/stems y progreso | Filtrar, buscar, ordenar, Practicar, Eliminar con confirmación, Importar tab |
| **Práctica** | Selector de pista (guitarra/bajo/batería), mapa de secciones, visor de tablatura con cursor, transporte (play/stop/bucle/seek/velocidad/metrónomo), mezcla de stems o MIDI, tarjeta de guitarra | Play/pausa con cursor animado, bucle por sección, velocidad, metrónomo, selector de pista, fuente Stems/MIDI, modos «Sin guitarra»/«Solo guitarra»/«Canción completa», M/S/volumen, añadir audio → separar pistas → cancelar, preset y acceso al pedalboard. En canciones sin stems la fuente inicial es «Tab (MIDI)»: cambia a «Stems» para añadir audio o separar pistas |
| **Guitarra** | Estado del dispositivo, cadena de pedales con selector de tema y `IN`/`OUT`, inspector de parámetros, afinador, presets | Cambiar tema de pedales, seleccionar pedal, editar parámetros con sliders, bypass (switch), **reordenar arrastrando o con flechas**, añadir efecto (diálogo filtrado por tema), quitar, cambiar preset, guardar (toast) |
| **Ajustes** | Audio (buffer/frecuencia/latencia), modelos de stems y caché, fuentes de tabs, apariencia, acerca de | Latencia calculada en vivo, elegir modelo, borrar caché con confirmación, tema Sistema/Claro/Oscuro, abrir onboarding |
| **Diálogos** | Onboarding (3 pasos), Importar tab, Confirmación, Añadir efecto | Navegación completa con teclado, cierre con `Esc` y botón visible |

## Detalles de construcción

- **Accesibilidad:** enlace «Saltar al contenido», landmarks y un `h1` por vista, controles nativos (`button`, `input`, `select`, `dialog`, `progress`), foco visible, nombres accesibles, regiones vivas para anuncios, estados de arrastre anunciados, `prefers-reduced-motion` respetado.
- **Temas:** claro y oscuro con tokens CSS; el selector de Ajustes y el botón de la barra lateral se mantienen sincronizados. Los temas de pedales son independientes del tema claro/oscuro de la app.
- **Atajos:** `/` enfoca Buscar; en Práctica, `Espacio` reproduce/pausa (fuera de controles), `L` alterna bucle y `M` metronomía.
- **Responsive:** pensado para escritorio; por debajo de ~920 px la barra lateral pasa a barra superior y las columnas se apilan.
- **Guías aplicadas:** Modern Web Guidance (HTML semántico, layout, accesibilidad, sliders, diálogos, toasts con `popover="manual"`, reordenamiento accesible, navegación). Ver `docs/06-investigacion-fuentes.md`.

## Qué observar con ojo crítico

1. ¿La estética **grunge / inspirada en el grunge de Seattle** transmite lo que buscas? ¿Más limpia, más cruda o así está bien? ¿El modo oscuro te gusta?
2. En Práctica, ¿se entiende la diferencia entre **Stems** y **Tab (MIDI)**, y entre **Sin guitarra** y **Solo guitarra**?
3. En Guitarra, ¿los **temas de pedales** (Grunge 91, 8-bit, Bleach) se sienten como productos distintos y coherentes? ¿Qué otros temas te gustaría ver?
4. ¿Arrastrar desde la agarradera y con flechas es cómodo? ¿Los efectos firma (Fuzz, Bitcrusher) y los presets temáticos te gustan?
5. ¿Qué flujo falta o qué paso sobra antes de pasar a los spikes de la Fase 0?

> Recuerda: el prototipo no reproduce sonido. Las tarjetas «Tu guitarra», los medidores, los stems, el transporte y los temas son simulaciones visuales para validar la interfaz.
