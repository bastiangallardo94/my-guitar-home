# 12 · Reproductor de tabs: referencias de Songsterr y mejoras

> **Estado:** implementado (diciembre 2026). Continúa
> [`docs/10-practica-enfoque.md`](10-practica-enfoque.md).

## 1. Revisión de Songsterr

Se revisó la ayuda oficial de Songsterr
(<https://www.songsterr.com/help>) y su descripción del producto. Lo más
valioso para nuestro reproductor:

| Aspecto | Cómo lo hace Songsterr | Nuestra decisión |
| --- | --- | --- |
| Cursor visible | Cursor verde por nota/beat y resaltado del compás; las notas activas se iluminan | Cursor CSS propio sobre alphaTab: barra de compás amarilla translúcida, línea de beat naranja y notas activas resaltadas |
| Auto-scroll | Solo desplaza cuando el playback cambia de línea, mostrando la línea actual y la siguiente. Si desplazas a mano, no salta inmediatamente; al cambiar de línea retoma | `ScrollMode.OffScreen` con `scrollOffsetY = 18` y velocidad 260 ms; no fuerza scroll en cada compás |
| Volver al cursor | "Pausa y pulsa Play" devuelve al cursor | Al hacer seek (barra, flechas, clic en tab) llamamos a `scrollToCursor()`; al pulsar Play el brillo/scroll sigue funcionando |
| Doble clic en beat | Doble clic en un beat busca y reproduce desde ahí | Implementado: doble clic en un beat hace seek por tick y arranca si estaba en pausa |
| Cursor/posición actual | El beat activo y el compás son siempre visibles | Chip `Compás N · Tiempo B/T` junto al tiempo en el transporte, actualizado con `playerPositionChanged` |
| Atajos | Espacio, `←/→`, `Backspace`, `L`, `S`, `T`, `Shift+←/→`, `M`, `Alt+M`, `C`, `N`, `Esc`, doble clic | Ya teníamos casi todos; añadimos `,` / `.` para ±1 compás y documentamos el doble clic y el movimiento por compás en el panel de Atajos |
| Click en la tab | Mueve la posición / selección | `enableSeekToClick = true` (un clic busca) y `enablePlaybackRangeSelection = false` para que la selección nativa no choque con nuestro bucle A–B |
| Otros | Cambio Tab/Sheet (`Shift+N`), impresión (`P`), Track Autoswitch, letras/acordes, exportación | Candidatos para fases siguientes; no bloquean el estudio actual |

## 2. Qué se corrigió

### 2.1 El cursor era invisible

alphaTab crea los elementos `.at-cursors`, `.at-cursor-bar` y
`.at-cursor-beat`, pero **no incluye CSS por defecto**: son `div` de 1×1 px sin
fondo que se escalan con `transform`. Nuestra app nunca los estilizaba, así que
el playback avanzaba pero no se veía dónde estabas.

En `src/styles.css` se añadió:

- `.at-cursor-bar`: fondo amarillo translúcido, borde izquierdo naranja y borde
  derecho tenue; ocupa el compás activo.
- `.at-cursor-beat`: línea vertical naranja de 3 px con halo, animada entre
  beats (`enableAnimatedBeatCursor`).
- `.at-highlight *`: notas del beat activo teñidas con `--slider-fill`.

### 2.2 Auto-scroll y seguimiento

- `createSettings()` fija `scrollMode = alphaTab.ScrollMode.OffScreen`,
  `scrollOffsetY = 18` y `scrollSpeed = 260`.
- El contenedor de scroll sigue siendo `.tab-scroll` (se asigna
  `settings.player.scrollElement = scrollRef.current`).
- `seekToMs()` programa un `scrollToCursor()` a 80 ms para que un seek en pausa
  (barra de progreso, flechas, clic) deje visible el compás destino.

### 2.3 Posición actual

`barBeatForTick()` recorre los `masterBars` de alphaTab (respetando compases de
distinta métrica) y calcula compás y tiempo actuales. El resultado se guarda en
`barBeat` y se muestra:

- En el transporte: `Compás 14 · Tiempo 2/4` (chip `bar-beat-chip`).
- Se actualiza con `playerPositionChanged` (sirve para stems, synth nativo,
  YouTube y synth WebAudio de alphaTab).

### 2.4 Doble clic en un beat y salto por compás

- En `at.beatMouseDown` se detectan dos pulsaciones sobre el mismo tick en
  menos de 380 ms: se busca el tick con `at.tickPosition` y, si estaba en
  pausa, se llama a `at.playPause()`. Funciona en todas las fuentes porque
  alphaTab lo traduce al handler externo de stems/synth/YouTube.
- `,` y `.` mueven el cursor ±1 compás (usando el BPM actual y los beats del
  compás) y se añadieron al panel de Atajos.

## 3. Cómo probarlo

1. Abre una canción en **Práctica** y pulsa Play: la barra amarilla y la línea
   naranja deben avanzar por la tab; las notas activas se tiñen.
2. Deja sonar: al salir de pantalla el compás activo se recoloca con la línea
   siguiente visible. Si haces scroll manual, no salta hasta el siguiente
   cambio de línea.
3. Clic (o `←/→`, `,`/`.`) en otra parte: el chip de compás/tiempo cambia y la
   vista se desplaza al cursor.
4. Doble clic sobre un beat: empieza a sonar desde ese beat.
5. Modo Enfoque (`F`): mismos controles y chip en el transporte flotante.

## 4. Siguientes ideas tomadas de Songsterr

- Atajo `Shift+N` para alternar tablatura/partitura (alphaTab ya renderiza
  ambos; falta toggle de `staveProfile`).
- Impresión/exportación PDF de la tab.
- Auto-switch de pista por secciones de la canción.
- Mini-mapa lateral con secciones/compases y marcadores de bucle.
- Pitch shift independiente de la velocidad (hoy los stems usan time-stretch
  sin cambiar tono; falta transposición).
