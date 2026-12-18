# Prototipo de diseño

`prototipo.html` es un mockup interactivo de alta fidelidad de **My Guitar Home** para validar la dirección visual, la navegación y los flujos antes de escribir la aplicación.

- **Cómo abrir:** doble clic o `xdg-open design/prototipo.html` (Chrome/Chromium/Edge/Firefox recientes). No necesita servidor ni instalar nada. Las fuentes se cargan desde `design/fonts/`.
- **Naturaleza:** archivo único con HTML + CSS + JavaScript embebidos, sin dependencias externas. No hay backend ni audio real: el transporte, los medidores, la separación de stems y los estados se simulan con JavaScript para poder recorrer los flujos.
- **Pantallas:** `#buscar`, `#biblioteca`, `#practica`, `#guitarra`, `#ajustes`. También hay diálogos de importar, confirmación, onboarding y añadir efecto.
- **Datos:** canciones, artistas, cifras y tabs son ficticios y originales. Songsterr aparece solo como ejemplo del catálogo de búsqueda con enlace externo.

## Mapa de pantallas

| Pantalla | Qué muestra | Interacciones del prototipo |
| --- | --- | --- |
| **Buscar** | Input de búsqueda, filtros por instrumento/dificultad/origen, resultados locales y de catálogo, zona de importación | Búsqueda en vivo, filtros, abrir canción local en Práctica, "Tengo el archivo…" precargado, importar por diálogo/arrastre |
| **Biblioteca** | Resumen, filtros, tarjetas de canciones con estado de audio/stems y progreso | Filtrar, buscar, ordenar, Practicar, Eliminar con confirmación, Importar tab |
| **Práctica** | Selector de pista (guitarra/bajo/batería), mapa de secciones, visor de tablatura con cursor, transporte (play/stop/bucle/seek/velocidad/metrónomo), mezcla de stems o MIDI, tarjeta de guitarra | Play/pausa con cursor animado, bucle por sección, velocidad, metrónomo, selector de pista, fuente Stems/MIDI, modos "Sin guitarra"/"Solo guitarra"/"Canción completa", M/S/volumen, añadir audio → separar pistas → cancelar, preset y acceso al pedalboard. En canciones sin stems la fuente inicial es "Tab (MIDI)": cambia a "Stems" para añadir audio o separar pistas |
| **Guitarra** | Estado del dispositivo, cadena de pedales con `IN`/`OUT`, inspector de parámetros, afinador, presets | Seleccionar pedal, editar parámetros con sliders, bypass (switch), reordenar con botones, añadir efecto (diálogo), quitar, cambiar preset, guardar (toast) |
| **Ajustes** | Audio (buffer/frecuencia/latencia), modelos de stems y caché, fuentes de tabs, apariencia, acerca de | Latencia calculada en vivo, elegir modelo, borrar caché con confirmación, tema Sistema/Claro/Oscuro, abrir onboarding |
| **Diálogos** | Onboarding (3 pasos), Importar tab, Confirmación, Añadir efecto | Navegación completa con teclado, cierre con `Esc` y botón visible |

## Detalles de construcción

- **Accesibilidad:** enlace "Saltar al contenido", landmarks y un `h1` por vista, controles nativos (`button`, `input`, `select`, `dialog`, `progress`), foco visible, nombres accesibles, regiones vivas para anuncios, `prefers-reduced-motion` respetado.
- **Temas:** claro y oscuro con tokens CSS; el selector de Ajustes y el botón de la barra lateral se mantienen sincronizados.
- **Atajos:** `/` enfoca Buscar; en Práctica, `Espacio` reproduce/pausa (fuera de controles), `L` alterna bucle y `M` metronomía.
- **Responsive:** pensado para escritorio; por debajo de ~920 px la barra lateral pasa a barra superior y las columnas se apilan.
- **Guías aplicadas:** Modern Web Guidance (HTML semántico, layout, accesibilidad, sliders, diálogos, toasts con `popover="manual"`, reordenamiento accesible, navegación). Ver `docs/06-investigacion-fuentes.md`.

## Qué observar con ojo crítico

1. ¿La portada (Buscar) explica la propuesta y lleva naturalmente a la práctica?
2. En Práctica, ¿se entiende la diferencia entre **Stems** y **Tab (MIDI)**, y entre **Sin guitarra** y **Solo guitarra**?
3. ¿El visor de tablatura con el mapa de secciones y el transporte deja suficiente espacio para la tab?
4. ¿El pedalboard horizontal + inspector es cómodo? ¿Los botones de reordenar son suficientes o prefieres arrastre?
5. ¿Los textos, la paleta y la tipografía transmiten "limpio" y "guitarra" sin parecer un DAW?
6. ¿Qué flujo falta o qué paso sobra antes de pasar a los spikes de la Fase 0?

> Recuerda: el prototipo no reproduce sonido. Las tarjetas "Tu guitarra", los medidores, los stems y el transporte son simulaciones visuales para validar la interfaz.
