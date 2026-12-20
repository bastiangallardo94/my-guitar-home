# 10 · Práctica: controles estilo Songsterr y Modo Enfoque (pantalla completa)

> **Estado:** implementado (validado por el usuario). Mockup visual: [`design/practica-enfoque.html`](../design/practica-enfoque.html).
> Decisiones validadas: botón **«Pantalla completa»**, pedalboard en **modal centrado**, botones flotantes **siempre visibles**, atajos de teclado incluidos, sin editor/revisiones y doble clic en beat para una fase posterior.
>
> **Actualización (dic 2026):** el cursor visible, el auto-scroll, el compás/tiempo actual, el doble clic en beat y el rediseño de los botones flotantes ya están implementados; ver [`12-reproductor-songsterr.md`](12-reproductor-songsterr.md).

## 1. Objetivo y alcance

Llevar la vista **Práctica** a un flujo de estudio más cómodo y rápido, tomando lo mejor del reproductor de Songsterr (transporte completo, bucle, velocidad, herramientas, atajos de teclado y vista limpia) y adaptándolo a lo que nuestra app ya sabe hacer (alphaTab + motor nativo, stems, time-stretch, synth nativo, YouTube, pedalboard, metrónomo, count-in y speed trainer).

El cambio tiene dos piezas:

1. **Controles de práctica estilo Songsterr** en la vista normal: transporte compartido, selección de bucle A–B arrastrable, navegación por compases/beats, atajos de teclado y controles de pista/mezcla más directos.
2. **Modo Enfoque (pantalla completa):** el tab ocupa toda la ventana y las herramientas pasan a **botones flotantes** que se pueden mostrar u ocultar sin salir de la práctica: transporte, bucle, velocidad, herramientas, pedalboard, mezcla/stems, fuente y vista.

**Fuera de alcance en esta iteración:** editor de tablatura/revisiones estilo Songsterr, impresión, transcripción IA y sincronización de cuentas. La app sigue siendo un reproductor/estudio local sobre tabs importadas.

## 2. Principios de experiencia

1. **La tab manda.** En pantalla completa, al menos el 75–80 % del área útil debe quedar libre para la tablatura; los flotantes viven en zonas reservadas (arriba y abajo) con fondo sólido legible.
2. **Cero duplicación de estado.** Los controles de la vista normal y del Modo Enfoque usan los mismos componentes y el mismo estado de práctica (transporte, bucle, velocidad, herramientas, fuente, mezcla y pedalboard). Un cambio en un modo se refleja inmediatamente al volver al otro.
3. **Todo a mano sin salir de la tab.** Enfoque, bucle, velocidad, metrónomo, count-in, trainer, pista y pedalboard se pueden controlar sin abandonar la vista.
4. **Descubrible pero discreto.** Los flotantes tienen tooltips, etiquetas accesibles y un panel de **Atajos** (`?`); se pueden contraer/ocultar cuando no se usan.
5. **Consistencia con el diseño existente.** Los flotantes usan los mismos tokens de «Garaje 91» (papel, tinta, borde de 1,5–2 px, sombra dura) y respetan los temas de pedales solo en los componentes del pedalboard.

## 3. Modos de vista

### 3.1 Vista normal (mejorada)

Se mantiene la estructura actual de dos columnas (tab + transporte + tarjetas auxiliares a la izquierda; stems/mezcla a la derecha), pero:

- El transporte y las herramientas se extraen a componentes reutilizables y ganan:
  - Barra de progreso con **marcadores A/B arrastrables** y rango de bucle resaltado.
  - Botones de navegación por compás/beat (`⏮`/`⏭` o `←`/`→` contextuales) y `⌂` volver al inicio/A.
  - Selector de pista más compacto y accesible desde teclado.
  - Indicador de BPM efectivo junto a la velocidad.
- Botón **«Pantalla completa»** (`⛶`) en la cabecera y en el transporte.
- Atajos de teclado activos también en vista normal (ver sección 6).

### 3.2 Modo Enfoque / pantalla completa

**Entrada:**

- Botón `⛶ Pantalla completa` en la cabecera de Práctica / transporte.
- Atajo `F` (cuando el foco no está en un campo de texto; ver sección 6).
- Desde el panel de vista en cualquiera de los dos modos.

**Qué cambia:**

- La ventana pasa a pantalla completa nativa de Tauri (`setFullscreen(true)`, con fallback a Fullscreen API del WebView si falla).
- Se oculta el cromo de la app: barra superior, cabecera de Práctica, barra de pistas y panel lateral de stems/YouTube.
- Se conserva el estado exacto: posición, reproducción, bucle, velocidad, pista seleccionada, fuente, mezcla y pedalboard.
- El área de la tab se expande a toda la ventana con `padding` superior e inferior reservados para los flotantes, de modo que el cursor y la línea activa nunca queden tapados.

**Salida:**

- Botón `Salir` / `⛶` o `Esc` (si hay un panel flotante abierto, el primer `Esc` cierra el panel y el segundo sale del Modo Enfoque).
- Al salir se restaura el foco en el botón que abrió el modo y la posición de scroll de la tab.

## 4. Wireframes

### 4.1 Vista normal (referencia)

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ topbar: marca · Buscar Biblioteca Práctica Guitarra · canción · Ajustes      │
├──────────────────────────────────────────────────────────────────────────────┤
│ ← Biblioteca  PRÁCTICA  Canción · Artista          [Pedalboard] [⛶ Pantalla] │
│ Pistas: (● Guitarra) (Bajo) (Batería)                                        │
├───────────────────────────────────────────────┬──────────────────────────────┤
│ ┌───────────────────────────────────────────┐ │ Canción y stems              │
│ │              alphaTab                     │ │  Fuente: [Stems|MIDI]        │
│ └───────────────────────────────────────────┘ │  Sin guitarra / Solo / Todo  │
│ ┌───────────────────────────────────────────┐ │  Voces  [M][S] ──●──          │
│ │ ■  ▶  Bucle  A B 00:12/02:34 ──A══B────── │ │  Batería[M][S] ──●──          │
│ │ Velocidad ──●── 0.80×   Metrón/Count-in   │ │  Guitarra[M][S] ────          │
│ │ Herramientas: A–B · Metrónomo · Trainer   │ │  [Exportar] [Borrar stems]   │
│ └───────────────────────────────────────────┘ │                              │
│ [Video de YouTube]                             │                              │
└───────────────────────────────────────────────┴──────────────────────────────┘
```

### 4.2 Modo Enfoque (pantalla completa)

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ ╭──────────────────────────────╮              ╭────────────────────────────╮ │
│ │ ♪ Canción · Artista          │              │ − 115 % +  ⚙  ⛶ Salir     │ │
│ │ [Guitarra · E standard ▾]    │              │                            │ │
│ ╰──────────────────────────────╯              ╰────────────────────────────╯ │
│                                                                              │
│            Intro        Verso              Coro                 Puente       │
│   e ───────3────0─────────────3────0────────────────3──0──────────────────  │
│   B ─────────────────────────────────────────────────────────────────────  │
│   G ────────2──────0────────────────2──────0────────────────2──0─────────  │
│   D ─────────────────────────────────────────────────────────────────────  │
│   A ─────────────────────────────────────────────────────────────────────  │
│   E ─────────────────────────────────────────────────────────────────────  │
│                         │ cursor                                        │   │
│                         ▼                                                   │
│                                                                              │
│                     ╭───────────────────────────────────────────────╮        │
│                     │ ■  (▶)  ⟲  A B  00:12 / 02:34                  │        │
│                     │ ──────●───A═══════B─────────────── 0.80× − +   │        │
│                     │ [Metrónomo] [Count-in] [Trainer]               │        │
│                     ╰───────────────────────────────────────────────╯        │
│                                        ╭────╮╭────╮╭────╮╭────╮╭────╮         │
│                                        │🎛 ││🛠 ││🎚 ││♪  ││?  │         │
│                                        │Pedal││Herr││Mezcla││Fuente││Atajos│        │
│                                        ╰────╯╰────╯╰────╯╰────╯╰────╯         │
└──────────────────────────────────────────────────────────────────────────────┘
        ╰── clúster superior izquierdo (canción + pista)
        ╰── clúster superior derecho (zoom/vista/ajustes/salir)
        ╰── dock central inferior (transporte + bucle + velocidad + herramientas)
        ╰── raíl inferior derecho (botones flotantes que abren paneles)
```

### 4.3 Paneles flotantes

Los botones del raíl derecho abren **un panel flotante a la vez**, anclado encima del dock o pegado al borde derecho con ancho máximo ~420 px (en ventanas angostas pasa a hoja inferior). Se cierran con `Esc`, clic fuera o pulsando de nuevo el botón.

| Botón | Panel | Contenido |
| --- | --- | --- |
| **Pedalboard** | Rig rápido flotante | Selector de preset y tema, cadena compacta de pedales con bypass, parámetros del pedal seleccionado y enlace **Abrir pedalboard completo →**. Reutiliza la lógica de `QuickRigModal`; en el modo normal el botón «Pedalboard rápido» abre el modal actual o este mismo panel. |
| **Herramientas** | Práctica | Metrónomo, count-in, speed trainer (intervalo, step, objetivo), estado del bucle A–B, botón **Atajos**. |
| **Mezcla** | Audio y stems | Fuente `Stems` / `Tab (MIDI)`, modos rápidos (`Sin guitarra`, `Solo guitarra`, `Todo`), filas de stems con M/S/volumen, y (acordeón) `Exportar backing` y `Borrar stems`. |
| **Fuente / Video** | YouTube | Cargar/pegar enlace, usar vídeo como fuente, etapa del reproductor y estado de sincronización. |
| **Vista / Ajustes** | Vista | Zoom (`−`/`+`/restablecer), modo de layout de la tab, `Ocultar controles al reproducir` (opcional) y `Mostrar atajos`. |
| **Atajos (`?`)** | Ayuda | Lista de atajos de teclado agrupada por categoría; botón cerrar. Se puede abrir también desde el panel de herramientas. |

## 5. Transporte y controles (estilo Songsterr)

Todos los controles existen una sola vez como componentes compartidos; en Modo Enfoque se presentan en el dock flotante.

### 5.1 Dock principal inferior

1. **Transporte:** Detener (`■`), Reproducir/Pausar (`▶`/`❚❚`), Bucle on/off (`⟲`), botón `A` y `B` para marcar el rango, botón `↺` volver al inicio del bucle o al principio.
2. **Tiempo + timeline:** tiempo actual / total, barra de progreso arrastrable, con **rango A–B resaltado** y **handles `A` y `B` arrastrables** (con teclado si tienen foco). Clic en la barra busca; `←`/`→` con foco en la barra mueven ±5 s (comportamiento actual) y `Home`/`End` van al inicio/fin.
3. **Velocidad:** botones `−`/`+` (paso 0.05×), lectura `0.80×`, slider (0.50×–1.25×) en popover o inline según ancho, e indicador de BPM efectivo.
4. **Herramientas rápidas:** toggles de Metrónomo, Count-in, Speed trainer; el resto de ajustes del trainer están en el panel Herramientas.

### 5.2 Botones flotantes / raíl de acciones

- En Modo Enfoque: columna o fila compacta de botones con icono + etiqueta corta (`Pedalboard`, `Herramientas`, `Mezcla`, `Fuente`, `Atajos`) y tooltip + `aria-label`.
- En vista normal: los botones equivalentes se mantienen en la cabecera/panel lateral; el botón «Pantalla completa» está siempre visible.
- En ventanas < 900 px los botones pueden agruparse en un único botón **Más** (`⋯`) que abre una hoja con los paneles, para no tapar la tab.

### 5.3 Controles de pista y mezcla

- **Selector de pista** (píldora en clúster superior izquierdo en enfoque): muestra pista activa; al pulsar abre un popover con la lista de pistas para cambiar la pista renderizada/sonorizada sin salir de pantalla completa.
- **Mezcla/Stems:** el panel flotante muestra los mismos controles que el panel lateral actual (M/S por stem, volumen, modos rápidos, fuente).
- Atajos `M` (mutear) y `Alt+M` (solo) actúan sobre el **stem enfocado** en el panel Mezcla si la fuente es `Stems`; si el panel no está abierto, actúan sobre `guitar` cuando existe (y muestran un toast indicando qué se cambió). En `Tab (MIDI)` el control de pista principal es el selector de pista.

### 5.4 Bucle A–B y navegación

- Marcar `A`/`B` en la posición actual; si ya existe `B` y se marca nuevo `A`, se reordena/limpia como hoy.
- Arrastrar los handles `A`/`B` sobre la barra de progreso para ajustar el rango con precisión; el rango se resalta entre ambos.
- Doble clic en un beat de la tab: **seeking y play desde ese beat** (a validar con la API de eventos de alphaTab; si no expone la posición del beat de forma fiable, se deja como fase 2 con detección por coordenada/tiempo).

## 6. Atajos de teclado (estilo Songsterr)

Se ignoran por completo cuando el foco está en `<input>`, `<textarea>`, `<select>` o `[contenteditable]`, y cuando hay un modal/panel con campo editable abierto. Un panel de **Atajos** (`?`) lista todos los atajos; los tooltips muestran la tecla.

| Tecla | Acción | Notas |
| --- | --- | --- |
| `Espacio` | Reproducir / pausar | Igual que `▶/❚❚`; también cancela count-in si está en curso. |
| `Esc` | Cerrar panel/menú o salir de pantalla completa | Capa superior primero: panel flotante → modal → Modo Enfoque. |
| `F` | Alternar Modo Enfoque / pantalla completa | `F11` también puede mapearse a pantalla completa nativa si el SO lo permite. |
| `L` | Activar/desactivar Bucle | Mantiene el rango A–B si existe. |
| `[` / `]` | Marcar A / B en la posición actual | Equivale a los botones A y B. |
| `Backspace` | Ir al inicio del bucle (o al inicio de la canción) | Como en Songsterr. |
| `←` / `→` | Mover el cursor/posición ±1 beat | Si el foco está en un control, se respeta la navegación nativa. |
| `Shift+←` / `Shift+→` | Mover el límite de bucle activo ±1 beat | Si no hay bucle, mueve el cursor ±1 compás. |
| `Shift+Space` o `,` / `.` | Retroceder/avanzar 1 compás | Alternativa si el layout del teclado no tiene `Shift+Space` cómodo. |
| `S` | Ciclar velocidad entre presets (`0.5 → 0.75 → 1.0 → 1.25 → 0.5`) | `+` / `-` ajustan ±0.05. |
| `+` / `-` | Subir/bajar velocidad 0.05× | Respeta 0.50×–1.25× y el speed trainer. |
| `N` | Activar/desactivar metrónomo | |
| `C` | Activar/desactivar count-in | |
| `M` | Mutear/solo del stem enfocado (`Alt+M` solo) | Si no hay stems, actúa sobre el stem `guitar` o avisa que no aplica. |
| `T` | Abrir/cerrar selector de pistas | En Modo Enfoque abre el popover de pistas. |
| `?` / `F1` | Abrir/cerrar panel de atajos | `F1` como alternativa para teclados sin `?` cómodo. |
| `1`…`9` | (Opcional fase 2) mostrar/ocultar panel flotante por índice | No imprescindible para la primera entrega. |

## 7. Pantalla completa y flotantes: detalles técnicos

- **Ventana Tauri:** usar `getCurrentWindow().setFullscreen(true/false)` (previa comprobación de permisos/capabilities). Si falla, fallback a `document.documentElement.requestFullscreen()` / `document.exitFullscreen()`. Mantener el estado de Modo Enfoque en un contexto/estado de Práctica, no dentro de un efecto que se pierda al re-renderizar.
- **Ocultar cromo:** aplicar `data-practice-focus="true"` en `document.documentElement` (o portal) mientras dure el Modo Enfoque; estilos específicos ocultan `.topbar`, `.practice-head`, `.track-bar`, `.stems-panel`, `.youtube-card` y convierten `.practice-layout` en una sola columna a pantalla completa. Al salir se elimina el atributo y se restaura el layout normal.
- **Área segura de la tab:** el contenedor del tab lleva `padding-block` equivalente a la altura de los clústeres superior/inferior (p. ej. `64px` arriba y `132px` abajo, ajustable por CSS custom properties) para que alphaTab pueda desplazar la línea activa sin quedar detrás de los flotantes. En ventanas bajas, el dock puede compactarse a una fila y ocultar etiquetas secundarias.
- **alphaTab:** al entrar/salir de pantalla completa, recalcular tamaño/scroll del host (`ResizeObserver` o `requestAnimationFrame` + método de resize de alphaTab si aplica) para evitar tab renderizada con ancho antiguo. Zoom: ajustar `settings.display.scale` (p. ej. 1.0–1.5) y re-renderizar; si no se puede cambiar en caliente sin perder posición, guardar tiempo/tick, aplicar y restaurar.
- **Persistencia:** `localStorage` `mgh.practiceView.v1` con `{ focusMode?: boolean; zoom: number; hudAutoHide: boolean; activePanel?: string | null; dockCollapsed?: boolean }`. `focusMode` no debe forzar pantalla completa al abrir la app; se recuerda como preferencia solo si el usuario lo pidió explícitamente (o se guarda solo zoom/HUD). Para la primera entrega basta persistir zoom, auto-hide y panel preferido; el Modo Enfoque se activa por sesión.
- **Paneles y foco:** paneles flotantes con `role="dialog"`/`aria-modal` solo si bloquean interacción; si son popovers no modales usar `aria-expanded`, `aria-controls`, cierre con `Esc`/clic fuera, y devolver foco al botón que los abrió. El panel de pedalboard reutiliza `QuickRigModal` o se extrae `QuickRigPanel` para no duplicar lógica ni estado.
- **Evitar regresiones:** el layout normal actual sigue siendo el punto de entrada; todos los componentes del transporte/mezcla se mueven a piezas compartidas sin cambiar la lógica de reproducción (alphaTab, motor nativo, YouTube, práctica).

## 8. Diseño visual de los flotantes

- **Superficie:** token `--surface` (o `--surface-2` en encabezados), borde `1.5–2px solid var(--border-strong)`, radio `12–16px`, sombra dura de 3–4 px (mismo lenguaje que tarjetas/botones existentes) y leve desenfoque/opacidad solo si el contraste se mantiene ≥ 4.5:1. No usar blanco puro ni sombras difusas grandes.
- **Clústeres:** `pointer-events: none` en el contenedor de zona y `pointer-events: auto` en cada tarjeta/botón para que el fondo siga siendo clicable/scrolleable fuera de los controles.
- **Dock:** una fila en ≥ 1200 px; dos filas compactas entre 760–1199 px; en < 760 px se colapsa a controles esenciales (`play`, `loop`, `A/B`, tiempo) + botón `⋯`.
- **Botones flotantes:** 44×44 px mínimo, icono 20–22 px + tooltip; en el raíl se permite etiqueta corta en escritorio. Foco visible con `--focus` 3 px.
- **Estados:** activo/pressed con `--accent-solid`/`aria-pressed`; bucle activo resaltado en `--teal-solid`/`--accent`; A/B con colores consistentes en timeline y botones; modo `prefers-reduced-motion` desactiva transiciones de apertura/auto-hide.
- **Temas:** los flotantes usan el tema general de la app; el contenido del panel Pedalboard respeta `data-pedal-theme` como hoy.

## 9. Arquitectura de componentes y archivos previstos

Refactor mínimo en Práctica para evitar dos implementaciones divergentes:

- `src/views/PracticeView.tsx`: contenedor de estado de sesión, efecto de alphaTab, fuente, mezcla, práctica; renderiza layout normal o Modo Enfoque.
- **Nuevos componentes sugeridos** (pueden vivir en `src/components/practice/`):
  - `TransportControls.tsx` / `TransportDock.tsx`: botones de transporte, timeline con handles A/B, velocidad, toggles rápidos.
  - `PracticeToolbar.tsx` / `ToolsPanel.tsx`: metrónomo, count-in, trainer, estado A–B.
  - `FloatingHud.tsx`: clúster canción+pista, clúster vista/zoom/salir, raíl de botones flotantes.
  - `FloatingPanel.tsx`: shell de panel flotante/popover con título, cierre, foco y `Esc`; reutilizable por Pedalboard, Mezcla, Fuente, Herramientas, Atajos.
  - `QuickRigPanel.tsx`: extraer el cuerpo de `QuickRigModal` para reutilizarlo en modo flotante (el modal normal pasa a envolverlo).
  - `MixerPanel.tsx` / `YouTubePanel.tsx` / `ShortcutsHelp.tsx`.
- `src/lib/practiceShortcuts.ts`: mapa de atajos, hook `usePracticeShortcuts`, filtros de inputs/modales y capas de `Escape`.
- `src/lib/practiceViewPrefs.ts`: lectura/escritura de `mgh.practiceView.v1` con debounce.
- `src/api.ts` + `src-tauri/capabilities/...`: comando/permiso de pantalla completa de ventana si se usa API Tauri de ventana.
- `src/styles.css`: bloque de estilos `practice-focus`, flotantes, dock, paneles y breakpoints.
- `src/lib/i18n.tsx`: nuevas etiquetas ES/EN y ayuda de atajos.
- `docs/09-accesibilidad.md` y `README.md`: actualizar tras implementación.

## 10. Plan de implementación por fases

### Fase 1 — Base compartida y controles Songsterr (vista normal)
1. Extraer transporte/timeline/herramientas/mezcla a componentes compartidos sin cambiar la lógica de reproducción.
2. Añadir atajos de teclado (`src/lib/practiceShortcuts.ts`) con guardas de inputs/modales y `Escape` por capas.
3. Implementar handles A/B arrastrables en timeline, navegación ±beat/compás, presets de velocidad y toggles por teclado.
4. Mantener el modal `QuickRigModal` existente usando el cuerpo extraído.
5. Tests: unitarios de mapeo de atajos y lógica de bucle/velocidad; smoke UI de vista normal (los 167 checks actuales siguen en verde + nuevos).

### Fase 2 — Modo Enfoque y flotantes
1. Añadir botón `Pantalla completa` + atajo `F`; fullscreen Tauri con fallback; ocultar cromo y recalcular alphaTab.
2. Montar `FloatingHud`: canción/pista, zoom/vista/salir, dock de transporte y raíl de botones.
3. Paneles flotantes: Pedalboard (reutilizando lógica de rig), Herramientas, Mezcla/Stems, Fuente/YouTube y Atajos.
4. Persistencia de zoom/preferencias; estados vacíos (sin stems, sin audio, sin YouTube) en paneles.
5. Tests: smoke UI con mock Tauri (pulsar `F`/botón, comprobar visibilidad de clústeres, abrir/cerrar cada panel, `Escape` por capas, que la tab siga renderizada, que los controles normal/enfoque compartan estado, resize ventana).

### Fase 3 — Pulido, accesibilidad y extras
1. Auto-hide opcional de HUD al reproducir; compactación responsive < 1200 / < 760 px.
2. Modal/panel de Atajos completo y tooltips con teclas.
3. Auditoría axe-core (especialmente paneles flotantes, foco, contraste sobre tab, orden de tabulación) y smoke de i18n ES/EN.
4. Opcional: doble clic en beat para reproducir desde ahí si la API de alphaTab lo permite; sección `Mapa`/marcadores si el score expone secciones fiables.
5. Actualizar README, docs de accesibilidad y prototipo/mockup si cambia el diseño final.

## 11. Criterios de aceptación

- [ ] `Pantalla completa` entra/sale con botón y `F`; `Esc` cierra primero paneles abiertos y luego sale; al salir se restauran layout, scroll y foco.
- [ ] En Modo Enfoque la tab ocupa el área principal y no queda tapada por los flotantes al desplazarse ni al hacer seek.
- [ ] Todos los controles existentes (play/pausa/stop, bucle A–B arrastrable, velocidad, metrónomo, count-in, speed trainer, pista, fuente, mezcla, pedalboard, YouTube) funcionan desde el modo normal y desde los flotantes de enfoque, compartiendo estado.
- [ ] Atajos estilo Songsterr funcionan sin interferir con inputs, selects, modales ni con la edición de parámetros; el panel de Atajos los documenta.
- [ ] El pedalboard flotante permite ajustar preset/tema/bypass/parámetros y abrir el pedalboard completo sin perder la sesión.
- [ ] Accesibilidad: navegación por teclado completa, `aria-pressed`/`aria-expanded`/etiquetas, foco visible, cierre con `Esc`, axe-core 0 violaciones en vista normal y enfoque/paneles, `prefers-reduced-motion` respetado.
- [ ] i18n ES/EN completo de textos nuevos.
- [ ] Tests Rust existentes, smoke UI actual + nuevos checks de enfoque/atajos/paneles y CI en los 3 SO en verde.

## 12. Puntos a validar antes de implementar

1. ¿El nombre visible preferido es **«Pantalla completa»** o **«Modo enfoque»**? (propongo botón «Pantalla completa», descripción «Modo enfoque».)
2. ¿El pedalboard flotante debe abrir un **panel lateral/drawer** (propuesto) o el modal actual centrado?
3. ¿Los botones flotantes deben estar siempre visibles (propuesto) o auto-ocultarse por defecto al reproducir, con opción configurable?
4. ¿Confirmas los atajos propuestos (`Espacio`, `F`, `L`, `A/B` o `[`/`]`, `←/→`, `Shift+←/→`, `M`, `Alt+M`, `T`, `N`, `C`, `S`, `+/-`, `?`)? ¿Hay alguno que choque con tu teclado/Omarchy?
5. ¿Incluimos el doble clic en beat para reproducir desde ahí en Fase 1/2 o lo dejamos como opcional tras validar API de alphaTab?
6. ¿Entendemos «control de tabs como Songsterr» como controles de reproducción/estudio (transporte, bucle, velocidad, pista, mezcla, atajos) y **no** como editor de partituras/revisiones?
