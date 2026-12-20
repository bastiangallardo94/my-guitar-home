# 11 · Pedales de efecto: cómo suenan los reales y cómo los modelamos

> **Estado:** investigación aplicada (diciembre 2026). Implementado en
> [`crates/dsp/src/lib.rs`](../crates/dsp/src/lib.rs) y en el catálogo de
> [`src/lib/rig.ts`](../src/lib/rig.ts).

## 1. Qué hay dentro de un pedal real

Un pedal de guitarra no es un bloque abstracto: es un circuito con una
topología concreta. Los bloques que más definen el sonido son:

| Bloque | Componentes típicos | Qué aporta |
| --- | --- | --- |
| Buffer / acoplamiento | Condensadores, resistencias, op-amps | Paso alto que quita DC y subgraves antes de saturar; impide que la cadena se desestabilice |
| Etapa de ganancia | Op-amp (TS, RAT), JFET (Fuzz Face), BJT (Big Muff), válvulas | Gana señal y define la dinámica; al saturar genera armónicos |
| Recorte no lineal | Diodos de silicio/germanio, transistores | Recorte simétrico o asimétrico; el asimétrico genera armónicos pares (cálido) |
| Red de tono | RC pasivos, stack de tono (TS, Big Muff, Marshall) | Moldea la respuesta en frecuencia: el "mid hump" del TS, el scoop del Muff |
| Modulación / tiempo | BBD, LFO, tanques de muelle, vactrols | Chorus, flanger, phaser, delay, trémolo, reverb; el BBD filtra y colorea las repeticiones |
| Compresión / puerta | Vactrol, OTA, JFET | Empareja dinámica o corta ruido; tiempos de ataque/release definen el carácter |

## 2. Enfoques de modelado

### 2.1 Caja negra (datos / redes neuronales)

Se graba el pedal real con múltiples niveles y se entrena una red (WaveNet,
LSTM, Linear, Sequential). **Neural Amp Modeler (NAM)** es el estándar abierto
para amplis y también se usa para pedales. Ventaja: fidelidad muy alta con
condiciones de uso parecidas. Limitaciones: necesita captura de cada ajuste,
puede no interpolar bien entre ajustes y no es "editable" por parámetros.

En esta app se usa caja negra para los **amplis y gabinetes**:

- Amplis: modelos `.nam` (biblioteca de 20 amplis en `public/amps/`).
- Gabinetes: respuestas de impulso `.wav` con convolución FIR (`Cabinet IR`).

### 2.2 Caja blanca (simulación circuital)

Se escribe el circuito con ecuaciones (análisis nodal KCL/MNA, variables de
estado, filtros digitales de onda/WDF, formulación port-Hamiltoniana) y se
resuelven las no linealidades con Newton-Raphson o métodos de punto fijo.
Referencias clásicas:

- **Yeh, Pakarinen, Välimäki (DAFx 2007)**, *"A Review of Digital Techniques
  for Modeling Distortion Circuits"*: compara simulación circuital, modelos
  físicos y aproximaciones; estudia el Tube Screamer y el Fuzz Face.
- **Yeh (2009)**, tesis doctoral en CCRMA/Stanford: simulación de circuitos de
  distorsión y amplificadores de guitarra.
- **Maru Audio**, *Analog circuit modeling docs*: modelos cuadráticos de JFET
  (`i_ds = k (v_gs - V_TO)^2`), emulación de op-amps y diodos, integración en
  tiempo real.

Ventaja: fidelidad e interacción realistas con cualquier ajuste. Coste: mucho
CPU y riesgo de inestabilidad numérica en tiempo real; requiere oversampling
y solucionadores cuidadosos.

### 2.3 Caja gris / físicamente informada (lo implementado)

Mezcla la topología y el comportamiento del circuito real con
aproximaciones eficientes en tiempo real:

1. **Sobremuestreo 2×** antes de cada etapa no lineal y filtrado FIR de
   diezmado, para reducir el aliasing que genera el recorte.
2. **Recorte asimétrico** (`tanh` o clip con umbrales distintos por semiciclo)
   para reproducir armónicos pares de válvulas/diodos.
3. **Condensadores de acoplamiento** (paso alto) y **DC blocker** para que las
   etapas asimétricas no desplacen la señal.
4. **Redes de tono pasivas** por ramas paso-bajo/paso-alto, no un simple filtro
   único.
5. **Realimentación** con filtro y saturación en delays/flangers.
6. **All-pass** en cascada para phasers y **LFO** para modulaciones.
7. Detección por envolvente para compresor, puerta y el *bias* hambriento del
   fuzz.

Es el compromiso que usan los emuladores de pedal en tiempo real: mantiene la
respuesta al toque y el carácter del circuito sin resolver un sistema no
lineal completo por muestra.

## 3. Catálogo implementado

Todos los efectos tienen parámetros compartidos atómicamente con la UI y no
reservan memoria en el hilo de audio (`FxChain::process_block`).

| Tipo (`rig.ts`) | Inspiración | Técnica principal | Parámetros |
| --- | --- | --- | --- |
| `gate` | Puerta de ruido | Envolvente con histéresis (abre/cierra con umbral distinto) | Umbral, Release |
| `comp` | Compresor de pedal | Detección de pico con ataque/release, rodilla suave de 6 dB y makeup | Sustain, Nivel, Ataque |
| `drive` | Overdrive de op-amp | Sobremuestreo 2×, acoplamiento 35 Hz, clip asimétrico suave, tono LP | Ganancia, Tono, Nivel |
| `distortion` | Distorsión de diodos | Clip duro asimétrico + suavizado, 2×, DC blocker | Ganancia, Tono, Nivel |
| `fuzz` | Fuzz de garaje | Bias hambriento por envolvente, puerta por envolvente, clip asimétrico | Ganancia, Tono, Nivel |
| `eq` | EQ 3 bandas | Filtros de un polo low/high + banda media derivada | Graves, Medios, Agudos |
| `chorus` | Chorus analógico | Dos delays modulados por LFO a 90°, interpolación lineal | Velocidad, Profundidad, Mezcla |
| `delay` | Delay analógico/BBD | Realimentación con filtro LP dependiente de Tono | Tiempo, Feedback, Mezcla, Tono |
| `reverb` | Reverb Schroeder | 4 peines + 2 all-pass con damping | Tamaño, Damping, Mezcla |
| `amp` | Amplificador simple | Saturación suave + EQ de 3 zonas | Drive, Graves, Presencia |
| `cab` | Gabinete aproximado | Paso alto, LP de presencia y resonancia | Mezcla, Resonancia, Presencia |
| `bitcrush` | Bitcrusher retro | Cuantización de bits + sample-and-hold | Bits, Sample rate, Mezcla |
| `ts` | **Tube Screamer** | Paso alto ~720 Hz en el camino de recorte, diodos asimétricos, suma del grave limpio, tono LP doble | Ganancia, Tono, Nivel |
| `muff` | **Big Muff** | Dos etapas de clip asimétrico en cascada con acoplamiento 110 Hz, stack LP/HP con scoop de medios | Sustain, Tono, Nivel |
| `rat` | **Pro Co RAT** | Op-amp de alta ganancia, diodos a masa asimétricos, filtro LP de 2 polos | Ganancia, Filtro, Nivel |
| `phaser` | **MXR Phase 90** | 4 etapas all-pass barridas por LFO, realimentación con saturación | Velocidad, Profundidad, Realimentación, Mezcla |
| `flanger` | **Boss BF-2** | Delay corto (0,9–7 ms) modulado con realimentación filtrada | Velocidad, Profundidad, Realimentación, Mezcla |
| `tremolo` | **Trémolo de bias/óptico** | Modulación de amplitud con morph seno → onda cuadrada | Velocidad, Profundidad, Forma |
| `nam` | Ampli neuronal | Captura `.nam` (WaveNet, LSTM, Linear, Sequential) con remuestreo | Entrada, Nivel, Mezcla |
| `ir` | Gabinete real | Convolución FIR directa con IR WAV (mono, hasta 2048 taps) | Mezcla, Nivel |

Presets nuevos de fábrica que combinan estos pedales: **Blues Screamer**
(`ts`), **Muro de Fuzz** (`muff`), **RAT de Metal** (`rat`), **Swirl Psych**
(`phaser` + `flanger`) y **Trémolo Surf** (`tremolo`).

## 4. Pruebas y límites

- `cargo test -p mgh-dsp` cubre: transparencia en bypass, cambio de señal y
  estabilidad de los 6 pedales nuevos, cadena completa con todos los efectos,
  delay con tono, IR, NAM lineal/remuestreo y carga de la biblioteca incluida
  (20 `.nam` WaveNet + 5 IRs).
- Límites actuales: sobremuestreo 2× (no 4×), modelos de diodo/transistor
  aproximados (no resolución MNA/WDF completa), sin variación de componentes
  ni tolerancias, sin NAM para pedales. Próximos pasos posibles: solver WDF
  para TS/Fuzz, oversampling 4× con halfband polifásico, capturas NAM de
  pedales icónicos y ecualizador gráfico por banda.

## 5. Referencias

- D. T. Yeh, J. Pakarinen, V. Välimäki, *A Review of Digital Techniques for
  Modeling Distortion Circuits*, DAFx 2007:
  <https://dafx.de/paper-archive/2007/Papers/p189.pdf>
- D. T. Yeh, *Digital Implementation of Musical Distortion Circuits by
  Analysis and Simulation*, Stanford CCRMA, 2009:
  <https://ccrma.stanford.edu/~dtyeh/papers/DavidYehThesisdoublesided.pdf>
- Maru Audio, *Analog circuit modeling docs*:
  <https://maru.audio/docs/dsp-circuit-modeling>
- Neural Amp Modeler (Steve Atkinson):
  <https://github.com/sdatkinson/neural-amp-modeler>
- `nam-rs` (inferencia NAM en Rust): <https://crates.io/crates/nam-rs>
