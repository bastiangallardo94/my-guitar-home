# 09 · Auditoría de accesibilidad

Última auditoría automatizada: diciembre de 2026, sobre la app Tauri real (frontend servido con Vite) en Chromium headless con **axe-core** (reglas WCAG 2.0/2.1 A y AA).

## Alcance y resultado

| Vista / estado | Violaciones |
| --- | --- |
| Biblioteca | 0 |
| Práctica (fuente Tab con synth nativo, transporte y herramientas) | 0 |
| Práctica · pantalla completa y paneles flotantes (herramientas, atajos) | 0 |
| Modal de pedalboard rápido | 0 |
| Guitarra · tema Garaje 91 | 0 |
| Modal de presets | 0 |
| Guitarra · tema Chip 8 | 0 |
| Guitarra · tema Fotocopia | 0 |
| Buscar | 0 |
| Ajustes | 0 |

## Correcciones aplicadas

- **Contraste**: `--text-3` oscurecido a `#62584c` (≥ 4.5:1 sobre `surface`, `surface-2` y `surface-3`); hovers de botones y barra de asignación con contraste correcto también en los temas **Chip 8** y **Fotocopia**.
- **Nombres accesibles**: la marca y el chip «Ahora en práctica» usan su texto visible como nombre accesible (sin `aria-label` que no coincidiera con el texto visible).
- **Teclado y foco**: enlace «Saltar al contenido»; `main` enfocable; modales con foco atrapado (`Tab`/`Shift+Tab`), cierre con `Escape`/clic fuera y foco devuelto al elemento que los abrió.
- **Transporte**: barra de progreso con `role="slider"`, `aria-valuetext` y flechas, `Home`, `End`, `PageUp`/`PageDown`; región `role="status"` oculta visualmente que anuncia cargando/sintetizando/cuenta atrás/reproduciendo/detenido.
- **Regiones en vivo**: toast (`role="status"`, `aria-live="polite"`, `aria-atomic="true"`) y estadísticas de práctica (`aria-live="polite"`).
- **Movimiento reducido**: `@media (prefers-reduced-motion: reduce)` desactiva animaciones y transiciones.
- **Formularios**: controles con `label` asociado o `aria-label` descriptivo; grupos segmentados con `role="group"` y `aria-pressed`.

## Limitaciones

- La auditoría automatizada no sustituye una pasada manual con **lector de pantalla real** (Orca en Linux, NVDA en Windows, VoiceOver en macOS); queda pendiente en hardware/CI con escritorio.
- Los mensajes de error devueltos por el backend Rust están en español y no se traducen todavía.
- La interfaz está disponible en español e inglés (selector en Ajustes); algunos mensajes de error del backend Rust siguen en español.
