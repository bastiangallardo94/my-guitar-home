# 05 · Plan de implementación, pruebas y riesgos

> Estrategia: **primero los riesgos** (spikes de audio y renderizado), luego **rebanadas verticales finas** que terminen en una app usable de principio a fin. Las estimaciones son orientativas para una persona dedicada a tiempo completo; en tiempo parcial se multiplican por 2–3.
>
> **Entorno principal de pruebas:** Linux (PipeWire/ALSA, posible JACK) + interfaz **Focusrite Scarlett 2i2** a 48 kHz. CI y builds cubren Linux, macOS y Windows; las pruebas de audio de macOS/Windows se apoyan en hardware prestado o betatesters.

## 1. Resumen de fases

| Fase | Nombre | Resultado | Duración orientativa | Criterio de salida |
| --- | --- | --- | --- | --- |
| **0** | Spikes y decisiones | Evidencia sobre los 6 riesgos técnicos; proyecto base creado | 2–3 semanas | Compuertas G0–G5 aprobadas (o plan B elegido) |
| **1** | MVP "Aprender y tocar encima" | Importar/buscar tab → practicar con cursor → audio + stems (quitar guitarra) → monitoreo de guitarra | 8–12 semanas | Demo de los 4 flujos base en los 3 SO |
| **2** | Rig de guitarra | Pedalboard propio con 10 efectos, NAM + IR, presets, afinador, latencia visible | 5–8 semanas | Cadena editable en tiempo real con bajo CPU y sin glitches |
| **3** | Pulido y práctica | Bucles A–B, entrenador de velocidad, estadísticas, exportar backing, sync YouTube, i18n | 4–6 semanas | Beta pública con documentación y releases firmados |
| **4** | Pro (exploratorio) | Hosting VST3/CLAP/AU, worker nativo GPU, ASIO/GPL, multipista/grabación | — | Se replantea según uso real |

## 2. Fase 0 — Spikes (2–3 semanas)

Cada spike es un experimento acotado con criterio de éxito medible y se documenta en `docs/spikes/` (decisión + medición + evidencia). No se construye UI de producto todavía.

| # | Pregunta | Método | Criterio de éxito | Plan B |
| --- | --- | --- | --- | --- |
| **S1** | ¿CPAL da duplex estable y de baja latencia en Linux, macOS y Windows con una interfaz USB? | Mini app Rust que enumera dispositivos, abre 48 kHz / 64–256, mide latencia real (loopback), *hot-plug*, *xruns* durante 30 min | Latencia ida y vuelta ≤ 10 ms con buffer 128 en los 3 SO (WASAPI en Windows); reconexión automática | Host específico por SO (WASAPI exclusivo, JACK/PipeWire); reevaluar requisito de latencia |
| **S2** | ¿alphaTab 1.9 renderiza bien y con fluidez dentro de Tauri, incluido WebKitGTK? | Fixture propio con guitarra + bajo + batería (GP + MusicXML); medir FPS de scroll/render, tiempo de carga, y probar `IExternalMediaHandler` con un reloj simulado | Render < 1,5 s; scroll fluido; cursor sincronizado con reloj externo; sin bugs bloqueantes en Linux | Cambiar shell a Electron reutilizando UI, core y motor |
| **S3** | ¿La separación de stems es suficientemente rápida y buena en el hardware objetivo? | Worker Python con `htdemucs_6s` (CPU) + prueba opcional BS-RoFormer/Mel-RoFormer Guitar; canción de prueba de 3 min creada o con licencia | Guitarra removida con calidad utilizable; tiempo ≤ ~4 min en CPU para 3 min de audio; cancelar y reintentar funcionan | Default Mel-RoFormer Guitar (2 stems) + cola en background; GPU opcional |
| **S4** | ¿Signalsmith Stretch mantiene calidad y CPU aceptables en stems a 0,5×–1,0×? | Benchmark de 4 stems estéreo 48 kHz con cambios de velocidad en caliente | Sin artefactos molestos; CPU total < ~25 % de un núcleo por stem; sin glitches | Calidad por debajo de 0,75×: reintentar con SoundTouch u otra librería |
| **S5** | ¿OxiSynth/rustysynth reproduce el MIDI de alphaTab con mute/solo y latencia despreciable? | Exportar SMF de una tab multi-pista, sintetizar con SoundFont y mezclar con el transporte | Latencia de eventos < 5 ms; CPU < 10 % con 3 pistas; cambio de pista/velocidad sin glitches | Usar el sintetizador Web Audio de alphaTab solo para "Tab (MIDI)" y mantener stems/entrada en el motor nativo |
| **S6** | ¿La compensación de latencia deja la guitarra en vivo alineada con los stems? | Tocar un patrón sobre un clic grabado; medir desfase con y sin compensación | Desfase percibido nulo; desfase medido ≤ 5 ms con buffer 128 | Ajuste manual de offset por dispositivo (slider en Ajustes) |

**Entregables adicionales de Fase 0:** repositorio inicializado (frontend Vite + Tauri + workspace Cargo + CI), decisión de licencia (GPLv3 vs MIT/Apache) y de estrategia de modelos, y este documento actualizado con los resultados.

> **Compuerta G0:** no empezar la Fase 1 hasta tener S1, S2 y S5 funcionando (o su plan B decidido). S3/S4/S6 pueden terminar en las primeras semanas de la Fase 1.

## 3. Fase 1 — MVP "Aprender y tocar encima" (8–12 semanas)

**Historia de usuario:** *"Importo o busco una tab, la veo y escucho, le agrego mi canción, le quito la guitarra y toco encima con mi guitarra conectada."*

### Alcance

1. **Shell y navegación:** Tauri + React + design tokens; navbar superior sin sidebar (máximo ancho para la tab); vistas Buscar, Biblioteca, Práctica, Guitarra (MVP: solo dispositivo/entrada/monitor + modal de pedalboard rápido) y Ajustes; onboarding.
2. **Biblioteca local:** importar `.gp3–.gp8`, `.gpx`, `.musicxml/.mxl`, `.capx`, `.alphatex`; extraer pistas y metadatos; SQLite + FTS5; borrar con confirmación.
3. **Búsqueda:** proveedor local + catálogo Songsterr (`/api/search` con `User-Agent` identificable y filtros de instrumento/dificultad); resultados con enlace a Songsterr; importación desde la UI.
4. **Práctica (tab):** render alphaTab; selector de pista (guitarra/bajo/batería); cursor sincronizado con el transporte nativo; play/pausa/stop/seek; bucle de sección; velocidad 0.5×–1.0×; metrónomo y count-in; fuente **Tab (MIDI)** con mute/solo por pista.
5. **Audio y stems:** adjuntar audio (MP3/FLAC/WAV/OGG/M4A); separación con `htdemucs_6s` (worker sidecar) con progreso y cancelación; mezclador de stems (M/S/volumen por stem); modos "Canción completa", "Sin guitarra", "Solo guitarra"; caché por hash; exportar backing WAV.
6. **Guitarra en vivo:** selección de dispositivo de entrada/salida, canal, buffer y sample rate; medidor de entrada; monitoreo con ganancia; compensación de latencia; latencia visible; estado conectado/desconectado.
   - **Pedalboard rápido (modal desde Práctica):** cambiar preset/tema, activar/desactivar pedales y ajustar parámetros del pedal seleccionado sin salir de la práctica; estado compartido con la página `Guitarra`; botón «Abrir pedalboard completo». En el prototipo ya está diseñado; en el MVP puede incluir un subconjunto (preset + parámetros) y completarse en la Fase 2.
7. **Empaquetado:** builds para Linux (`.deb`/AppImage), macOS (`.dmg` sin firmar en alpha), Windows (instalador NSIS sin firmar en alpha); updater configurado (firma propia).

### Fuera de Fase 1

Pedalboard completo (Fase 2), NAM/IR, presets, afinador, bucles A–B, estadísticas, YouTube, catálogo comunitario, hosting de plugins, grabación, i18n.

### Hitos y criterios de aceptación

| Hito | Incluye | Aceptación |
| --- | --- | --- |
| **M1 · Esqueleto** (sem. 1–2) | Tauri + CI + tokens + navegación + Ajustes básicos | App arranca en los 3 SO desde CI; navegación accesible; tests de humo |
| **M2 · Tab viva** (sem. 3–5) | Importar tab + Biblioteca + Practica con alphaTab + MIDI synth + transporte/loop/velocidad | Fixture con 3 pistas se reproduce con cursor sincronizado, cambio de pista, loop y 0.5× estables |
| **M3 · Buscar** (sem. 5–6) | Catálogo Songsterr + filtros + importar desde resultados + onboarding | Búsqueda responde y enlaza; importación crea canción; sin scraping |
| **M4 · Stems** (sem. 6–9) | Adjuntar audio + worker + cola/progreso/cancelar + mezclador de stems | "Sin guitarra" silencia el stem y persiste; cancelar funciona; caché reutilizada |
| **M5 · Guitarra en vivo** (sem. 9–11) | Dispositivos + entrada + monitoreo + latencia + tarjeta en Práctica | Tocar sobre "Sin guitarra" se siente alineado con buffer 128; reconexión USB funciona |
| **M6 · Alpha** (sem. 11–12) | Pulido, textos, estados vacíos/error, empaquetado, documentación de uso | Demo completa de los 4 flujos en Linux, macOS y Windows; checklist de aceptación firmado |

**Riesgos específicos de Fase 1:** latencia en Windows sin ASIO (mitigación: WASAPI + buffer configurable + guía de configuración), peso del worker Python (mitigación: runtime descargado bajo demanda), WebKitGTK (compuerta G0), tiempo del MIDI synth nativo (plan B S5).

## 4. Fase 2 — Rig de guitarra (5–8 semanas)

- **Motor DSP de efectos:** trait `Effect`, parámetros suavizados, registro; efectos Noise Gate, Compresor, Overdrive, Distortion, EQ 3 bandas, Chorus, Delay, Reverb; medición de CPU y *xruns*.
- **Amp y cab:** carga de modelos NAM en Rust y de IRs (convolución particionada FFT), control de nivel y latencia declarada.
- **UI de Guitarra:** pedalboard horizontal con `IN`/`OUT`, tarjetas de pedal con switch, perillas, selección, inspector con parámetros, reordenar con botones accesibles (y arrastre como mejora), añadir/quitar, diálogo de catálogo.
- **Presets:** fábrica (Clean, Crunch, Lead, Ambient), guardar/renombrar/duplicar, asignación a canciones, persistencia JSON.
- **Afinador:** detección de tono (YIN/autocorrelación) en el motor, nota + cents, visible en Guitarra (y opcionalmente en Práctica).
- **Integración con Práctica:** selector rápido de preset, medición de latencia total, aviso de CPU alta.
- **Temas de pedales v1:** sistema declarativo `theme.json` + tokens CSS + arte SVG + presets con tema; 2 temas pulidos sobre DSP real (**Garaje 91** con efecto Fuzz y preset Riff Crudo; **Chip 8** con Bitcrusher y preset Arcade 8-bit); validación (`themegen validate`) y Theme Lab; reordenar con arrastre desde agarradera + flechas; modal de pedalboard rápido completo. Ver [`07-temas-de-pedales.md`](07-temas-de-pedales.md).

**Aceptación:** cadena de 7 efectos a 48 kHz/128 con CPU estable (< 25 % de un núcleo en un equipo de referencia), cambios de parámetros sin clics ni cortes, reordenar efectos en caliente sin glitches, presets persisten entre sesiones, accesible por teclado.

**Riesgos:** CPU de NAM/reverb (mitigación: tamaño de bloque y modelos ligeros; medir desde el inicio), latencia con más efectos (mitigación: perfil de rendimiento y límites), complejidad de la UI del inspector (prototipo ya validado).

## 5. Fase 3 — Pulido y práctica (4–6 semanas)

- Bucles A–B por compases, *speed trainer* (incremento automático de velocidad), *count-in* configurable, recordatorio de sección.
- Métricas de práctica (tiempo por canción, rachas, velocidad máxima alcanzada), sin nube.
- Exportar backing sin guitarra en WAV/FLAC/MP3; exportar mezcla con la guitarra grabada (si se agrega grabación simple de una toma).
- Sincronización opcional con YouTube (iframe + `IExternalMediaHandler` de alphaTab, sin extraer audio).
- Importación de audio con más códecs; carátulas opcionales; i18n (es/en) y fechas localizadas.
- Mejoras de accesibilidad (auditoría axe + pruebas manuales con teclado y lector de pantalla), telemetría opt-in de errores, canal beta y firma/notarización de instaladores.

## 6. Fase 4 — Exploratorio

- **Plugins de terceros:** hosting VST3/CLAP (AU en macOS) en Rust (evaluar `nexus`/`vst3-host`), con escaneo, sandbox y UI genérica.
- **Worker nativo y GPU:** integrar `stems.cpp`/`demucs.cpp` (ggml, MIT) como sidecar nativo; backends CUDA/Metal/Vulkan; modelos con licencia compatible.
- **ASIO y licencia GPLv3**, WASAPI exclusivo, JACK/PipeWire avanzado.
- **Grabación multipista** y exportación tipo DAW ligero.
- **Catálogo comunitario** con tabs open-source y licencias explícitas.

## 7. Estrategia de pruebas

| Nivel | Qué se prueba | Herramientas |
| --- | --- | --- |
| Unitario Rust (core) | Importadores, extracción de metadatos, repositorio SQLite + migraciones, máquina de estados de trabajos de stems, registro de modelos, presets | `cargo test`, `tempfile`, fixtures propios |
| Unitario DSP | Filtros (respuesta en frecuencia), ganancias, *null tests* (bypass = señal idéntica), suavizado de parámetros, límites de parámetros, IR/NAM con vectores conocidos | `cargo test`, vectores y WAV de referencia |
| Motor de audio (offline) | Transporte/loop/seek por muestras, mezcla de stems con ganancias, programación de eventos MIDI, compensación de latencia | Render offline determinista a WAV + comparación numérica/con tolerancia |
| Integración | Protocolo worker (progreso, cancelar, error, reinicio), eventos IPC con *rate limit*, recolección de huérfanos | Procesos simulados + SQLite temporal |
| Frontend | Componentes accesibles (roles/teclado), estados de vistas, filtros de búsqueda, flujos de diálogos, sincronización de UI del prototipo | Vitest + Testing Library, Playwright |
| Manual de audio | Matriz SO × dispositivo (integrada, interfaz USB, Bluetooth solo como salida) × buffer; latencia, *xruns*, *hot-plug*, reconexión | Checklist por release, loopback de prueba |
| Rendimiento | Arranque, memoria en reposo, FPS de la UI durante reproducción, CPU del motor, tiempo de separación | Benchmarks en CI/equipo de referencia, presupuestos por release |

**Fixtures:** tabs propias (alphaTex/MusicXML generados) y audios sintéticos o con licencia explícita; nunca contenido con derechos de autor en el repo.

## 8. CI/CD y releases

```yaml
# Esquema de pipeline
on: [push, pull_request]
jobs:
  web:      # ubuntu: typecheck, lint, vitest, build de la UI
  rust:     # ubuntu: cargo fmt --check, clippy -D warnings, cargo test
  bundle:   # matriz ubuntu / macos / windows: tauri build (debug artifacts en PR)
  release:  # solo tags v*: tauri-action → .deb/AppImage/.dmg/.msi/.exe + updater.json firmado
```

- **Versionado:** SemVer; changelog generado desde Conventional Commits; canal `alpha` hasta Fase 3.
- **Firma:** updater propio de Tauri desde el primer release (clave privada fuera del repo, en secrets). Firma de código macOS (Developer ID + notarización) y Windows (certificado) requerida para releases públicos; en alpha se documenta cómo abrir la app sin firmar.
- **Plataformas:** Linux (x86_64, objetivo principal de desarrollo), macOS (Apple Silicon + Intel si el esfuerzo lo permite), Windows (x86_64). Empaquetado de sidecar: binarios por *target triple* (Tauri `externalBin`).
- **Documentación:** guía de usuario por flujo, guía de dispositivos de audio y latencia, FAQ de licencias/modelos, guía de contribución.

## 9. Presupuesto de riesgos

| Riesgo | Prob. | Impacto | Señal temprana | Mitigación |
| --- | --- | --- | --- | --- |
| WebKitGTK no rinde con alphaTab | Media | Alto | S2 lento o con artefactos en Linux | Compuerta G0 → Electron |
| Glitches de audio en algún SO | Media | Alto | Contadores de *xruns* en S1/M5 | Buffer configurable, host alternativo, equipo/driver documentado |
| Synth MIDI nativo no alcanza rendimiento | Media-baja | Medio | S5 con CPU alta o latencia | Plan B: synth Web Audio de alphaTab solo para fuente MIDI |
| Licencias de modelos impiden distribuir | Alta | Medio (largo plazo) | Consultas legales al publicar | Descarga opcional, proveedores enchufables, modelos alternativos |
| Worker Python pesa demasiado / problemas de empaquetado | Media | Medio | Setup > 30 min o antivirus bloqueando | Runtime descargado bajo demanda; migrar a binario nativo en Fase 4 |
| Songsterr cambia o restringe su API | Media | Bajo | Errores 4xx/5xx en el proveedor | Proveedor aislado; catálogo es complemento, la biblioteca local es el núcleo |
| Alcance se convierte en DAW | Alta | Alto | Pedidos de plugins/grabación antes de MVP | Fases con criterios de salida; backlog "Pro" separado |
| Un solo desarrollador / tiempo parcial | Alta | Medio | Estimaciones duplicadas | Rebanadas verticales, alcance mínimo por hito, documentación viva |

## 10. Backlog inicial priorizado (Fase 0–1)

1. Crear proyecto Tauri + React + TS + Cargo workspace + CI multiplataforma.
2. Spikes S1, S2 y S5 (compuertas).
3. Modelo de datos SQLite + migraciones + comandos de biblioteca.
4. Importador alphaTab + fixtures multi-instrumento + render en Práctica.
5. Transporte nativo + loop/velocidad/metrónomo + sincronización de cursor.
6. Synth MIDI nativo + export MIDI desde alphaTab + mezcla por pista.
7. Proveedor Songsterr + buscador local + UI Buscar/Biblioteca.
8. Adjuntar audio + worker de stems + protocolo + cola/cancelar + mezclador.
9. Dispositivos CPAL + entrada/monitoreo + latencia + tarjeta de guitarra.
10. Spikes S3, S4, S6, pulido, empaquetado y demo alpha.

## 11. Definition of Done (por historia)

- Funciona en Linux, macOS y Windows (o excepción documentada).
- Criterios de aceptación verificados manualmente y con pruebas automatizadas cuando corresponde.
- Sin asignaciones/bloqueos en el hilo de audio; sin regresiones de latencia/CPU por encima del presupuesto.
- Accesible por teclado, con foco visible y nombres accesibles; estados vacíos/carga/error cubiertos.
- Licencias y avisos actualizados; sin contenido con derechos de autor en el repo.
- Documentación de usuario y de arquitectura actualizada.
