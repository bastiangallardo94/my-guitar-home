# 07 · Temas de pedales: cómo generarlos y cómo funcionan

> Esta nota acompaña al prototipo ([`design/prototipo.html`](../design/prototipo.html)), donde el selector **Tema** de la vista `Guitarra` ya permite alternar entre **Grunge 91**, **8-bit** y **Bleach**. Ahí se ve la idea; acá se define cómo se convierte en un sistema real y extensible.

## 1. Qué es un tema de pedales

Un tema de pedales es un **paquete de identidad** para la cadena de efectos. Tiene dos capas que se pueden combinar libremente:

| Capa | Qué define | Ejemplo (8-bit) |
| --- | --- | --- |
| **Piel visual** | Colores, tipografía, forma de las tarjetas, perillas, interruptores, texturas y arte por tipo de efecto | Tarjetas cuadradas índigo con borde violeta, fuente pixel `Silkscreen`, perillas tipo barra y sprites 8×8 por pedal |
| **Pack funcional** | Efectos firma, presets, valores por defecto y nombres/descripciones con personalidad | Añade el efecto **Bitcrusher** (1–8 bits, reducción de sample rate) y el preset **Arcade 8-bit** |

Reglas de oro:

1. **La piel nunca rompe la cadena.** Cambiar de tema no reordena pedales, no borra efectos ni toca parámetros actuales: solo cambia cómo se ven y qué efectos/presets *nuevos* ofrece el catálogo.
2. **El pack funcional es declarativo.** Un tema elige entre efectos y variantes DSP que ya existen compilados en Rust y define valores por defecto dentro de rangos válidos. **No ejecuta código** en la UI ni en el hilo de audio.
3. **Cargar un preset del tema sí activa su tema** (`preset.theme`): así «Arcade 8-bit» trae su estética y su sonido juntos.
4. **Todo es local y portable.** Un tema se puede exportar como carpeta/zip y compartir; los presets son JSON.

## 2. Los tres temas del prototipo

| Tema | Inspiración | Piel visual | Firma funcional |
| --- | --- | --- | --- |
| **Grunge 91** (por defecto) | Grunge de Seattle de finales de los 80 y los 90: papel envejecido, fotocopias, cinta adhesiva, carteles | Papel `#efe8da` + tinta `#171411`, amarillo `#f2c230`, azul piscina `#2f7fa6`, naranja óxido `#d95a2b`, verde flannel `#3e6f62`. Titulares `Anton`, etiquetas `JetBrains Mono`, títulos `Fraunces`. Pedales con borde de tinta y sombra dura, knobs circulares | Efecto **Fuzz** (fuzz de garaje) + preset **Garaje 91** |
| **8-bit** | Consolas retro, cartuchos, CRT | Índigo `#191533`, borde `#8b7bff`, menta `#7cf5c4`, amarillo `#ffe066`; fuente `Silkscreen`, esquinas rectas, sombra dura negra, sprites pixelados 8×8 por tipo de efecto, perillas-barra e interruptores pixel | Efecto **Bitcrusher** (bits, sample rate, mezcla) + preset **Arcade 8-bit** |
| **Bleach** | Fotocopia cruda en blanco y negro, fanzine | Escala de grises, tramas de líneas, tipografía mono, bordes negros de 2 px y sombra dura; los pedales parecen recortes fotocopiados | Preset **Bleach 89** (sonido crudo, sin efecto extra) |

> **Sobre la inspiración y los nombres:** la paleta y la estética se inspiran en la época y el movimiento grunge (incluida la iconografía visual de la era *Nevermind*: amarillo, azul piscina, caras sonrientes, fotocopias). El prototipo usa nombres de trabajo («Grunge 91», «Bleach»). Antes de una distribución pública conviene hacer una pasada de nombres y assets para no usar marcas registradas, logotipos de bandas ni arte de álbumes: la inspiración de color y época no es un problema; usar el logo o el nombre de una banda como marca del producto sí puede serlo. Los temas son **nuestros**, con arte y textos propios.

## 3. Anatomía de un tema (modelo de datos)

En la app real cada tema vive en `themes/pedals/<id>/`:

```
themes/pedals/bit8/
├── theme.json            # identidad, tokens visuales y referencias
├── tokens.css            # opcional: variables CSS del tema (o dentro del JSON)
├── art/                  # arte por tipo de efecto (SVG o PNG 8×8/24×24/48×48)
│   ├── gate.svg … cab.svg, fuzz.svg, bitcrush.svg
├── presets/
│   └── arcade-8bit.json  # preset(s) del tema
└── LICENSE.md            # autoría y licencia del tema
```

`theme.json` (ejemplo abreviado de 8-bit):

```jsonc
{
  "schema": 1,
  "id": "bit8",
  "name": "8-bit",
  "description": "Pedales pixelados de consola retro.",
  "inspiration": "Consolas de 8 bits, CRT, cartuchos",
  "visual": {
    "tokens": { "pedalBg": "#191533", "pedalBorder": "#8b7bff", "pedalText": "#f5f1ff", "accent": "#7cf5c4", "accent2": "#ffe066" },
    "fonts": { "display": "Silkscreen", "labels": "Silkscreen", "values": "Silkscreen" },
    "shape": { "radius": 0, "borderWidth": 3, "shadow": "4px 4px 0 #07050f" },
    "texture": "scanlines",
    "artStyle": "pixel8",
    "art": { "gate": "art/gate.svg", "...": "art/<tipo>.svg" }
  },
  "functional": {
    "signatureEffects": [
      { "type": "bitcrush", "variant": "default", "defaults": { "bits": 5, "rate": 40, "mix": 75 } }
    ],
    "presets": ["Arcade 8-bit"]
  },
  "compatibility": { "appMinVersion": "0.2.0" }
}
```

**Tokens mínimos que un tema debe cubrir** (para que ningún estado quede sin estilo): fondo del pedal, borde, texto, texto secundario, color de acento por defecto, color de acento por efecto (o paleta de reemplazo), estado seleccionado, estado bypass, knob (fondo/relleno/valor), switch (on/off), tipografías, radio de borde, grosor de borde, sombra, y estilos de los bloques `IN`/`OUT`.

**Validación automática** (un comando `themegen validate <carpeta>` o test Rust):

1. `theme.json` cumple el JSON Schema.
2. Todos los `type` de `signatureEffects` existen en el registro de efectos (`dsp`); todos los parámetros y valores están dentro de los rangos del efecto.
3. Los presets referencian efectos existentes y no superan el máximo de nodos.
4. Hay arte para todos los tipos de efecto del catálogo base (o se usa el arte por defecto).
5. Contraste AA de texto sobre fondo del pedal (≥ 4.5:1) y de acentos/estados (≥ 3:1); el tema puede declarar excepciones justificadas.
6. Nada de código ejecutable: solo JSON, CSS con variables permitidas, SVG/imágenes y presets.

## 4. Cómo se construye la piel en la interfaz

- La UI (React) aplica el tema como un conjunto de **custom properties CSS** sobre el contenedor de la cadena (`[data-pedal-theme="bit8"]`) más unas reglas de forma (radio, borde, sombra, textura). El prototipo usa exactamente esta técnica con CSS puro.
- El arte por efecto es un SVG chico (por ejemplo una cuadrícula de 8×8 para 8-bit, o un sello de 1–2 tintas para Grunge). Se elige por `tipo` y se renderiza dentro de la tarjeta; en el motor real no afecta el audio.
- Los bloques `IN`/`OUT` y la leyenda de la cadena también siguen el tema, para que el tablero se vea coherente.
- Los estados obligatorios de cada pedal siguen siendo legibles con cualquier tema: normal, hover, seleccionado, en bypass, arrastrando y posición de drop.
- En el prototipo, la lógica está en `design/prototipo.html`: `PEDAL_THEMES`, `PIXEL_ART`/`pixelSVG()`, las reglas `#chain[data-pedal-theme="…"]` y `setPedalTheme()`.

## 5. Cómo se construye el pack funcional

1. **Catálogo de efectos** (`EFFECT_DEFS` en el prototipo; registro `dsp` en la app): cada efecto tiene `type`, categoría, parámetros con rango/paso/unidad y, opcionalmente, `theme` (efecto firma) y una `variant` de DSP.
2. **Tema activo:** el catálogo de «Añadir efecto» muestra los efectos base más los firma del tema activo. En 8-bit aparece **Bitcrusher** y no **Fuzz**; en Grunge 91 aparece **Fuzz** y no **Bitcrusher**. Los efectos que ya estén en la cadena se conservan aunque se cambie de tema.
3. **Presets con tema:** un preset puede declarar `theme`; al elegirlo, la app activa ese tema y carga la cadena. Los presets del prototipo son:
   - `Garaje 91` (Grunge): Noise Gate → Fuzz → Overdrive → Amp Clean → Cabinet → Reverb.
   - `Arcade 8-bit` (8-bit): Bitcrusher → Compresor → Overdrive → Delay → Reverb.
   - `Bleach 89` (Bleach): Noise Gate → Compresor → Amp Clean → Cabinet → Reverb.
4. **Efectos firma en la app real (Rust/DSP):** `Fuzz` (saturación asimétrica con clipping suave/duro conmutable y control de tono) y `Bitcrusher` (cuantización a N bits + sample-and-hold ajustable + mezcla). El tema solo los referencia; la implementación vive en `crates/dsp`, con pruebas de audio offline y parámetros suavizados.
5. **Interoperabilidad:** si un preset importado usa un efecto que no está instalado, se muestra el pedal en estado «no disponible» y se ofrece instalar/activar el pack; nunca se rompe la cadena.

## 6. Guía para generar un tema nuevo (paso a paso)

1. **Concepto en una frase.** Ej.: «pedales de casete de los 80: beige, ámbar, tipografía de etiqueta Dymo».
2. **Paleta.** Elegir 4–6 colores: papel/fondo, tinta, dos acentos y un color de éxito/error. Verificar contraste AA con el validador (texto ≥ 4.5:1). Definir equivalentes para modo claro y oscuro de la app.
3. **Tipografía.** Usar una de las fuentes ya empaquetadas (Inter, Fraunces, JetBrains Mono, Anton, Silkscreen) o añadir una OFL/Apache propia; declarar `display`, `labels` y `values`.
4. **Forma y textura.** Radio de borde, grosor de borde, sombra dura/suave, trama (puntos halftone, scanlines, fotocopia, rayas). Mantener las texturas sutiles para no afectar legibilidad.
5. **Arte por efecto.** Dibujar un icono por cada tipo de efecto base (12 en total con los dos firma) en un estilo único: p. ej. 8×8 píxeles con 2 tintas (estilo 8-bit), o sellos de 1 tinta (estilo Grunge/Bleach). Los SVG se guardan en `art/`.
6. **Firma funcional.** Definir como máximo 1–2 efectos firma y 1–3 presets que suenen coherentes con la inspiración (los efectos reutilizan el catálogo DSP existente; si hace falta un DSP nuevo, se implementa aparte en Rust y se registra).
7. **Copiar un tema base** (`themes/pedals/grunge/` o `bit8/`) y editar `theme.json` + tokens + arte + presets.
8. **Validar** con `themegen validate`, abrir el prototipo o el «Theme Lab» de la app y revisar estados (activo, bypass, seleccionado, drag), modo claro/oscuro, 1440/1280/820 px y accesibilidad.
9. **Versionar y licenciar.** `LICENSE.md` con autoría y licencia del tema (se recomienda CC BY 4.0 o la licencia del proyecto). Registrar `appMinVersion`.
10. **Compartir.** Exportar la carpeta como `.mgh-theme` (zip) o publicarla en el catálogo comunitario futuro.

### Ideas de generador / herramientas

- **Theme Lab** (página de desarrollo, Fase 2): un banco de pruebas con todos los pedales en todos los estados usando el `theme.json` cargado, más chequeo automático de contraste.
- **CLI `themegen`** (Rust o Node): `init` (copia plantilla), `validate` (JSON Schema + efectos + contraste), `preview` (sirve el Theme Lab), `pack` (empaqueta `.mgh-theme`).
- **Plantillas de arte:** rejilla 8×8 (píxel), sello circular 24×24 (tinta), etiqueta rectangular 48×24; conversión automática de un PNG a SVG de píxeles para el estilo 8-bit.
- **Paletas de ejemplo:** grunge de Seattle, consola de 8 bits, fotocopia, madera/amplificador de válvulas, neón synthwave, papel kraft.

## 7. Roadmap de temas

| Fase | Alcance |
| --- | --- |
| **Prototipo (actual)** | 3 temas visuales + packs funcionales simulados (catálogo filtrado, presets con tema, cambio de tema sin perder cadena, drag & drop y flechas) |
| **Fase 2 (con el rig real)** | `theme.json` + validación + 2 temas pulidos (Grunge 91 y 8-bit) sobre DSP real (Fuzz, Bitcrusher) + Theme Lab |
| **Fase 3** | Exportar/importar `.mgh-theme`, editor visual básico (tokens + arte + presets), 1–2 temas extra de ejemplo |
| **Fase 4** | Catálogo comunitario de temas con revisión de licencias y seguridad (sin código ejecutable) |
