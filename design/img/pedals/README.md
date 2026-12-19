# Arte de pedales

Ilustraciones SVG originales de los 12 tipos de efecto del prototipo, en estilo serigrafía de fanzine / grunge (tinta negra sobre papel crema con amarillo, naranja óxido, azul piscina, verde flannel y toques de índigo). Se generan con [`design/tools/generate_pedal_art.py`](../../tools/generate_pedal_art.py):

```bash
python3 design/tools/generate_pedal_art.py
```

| Archivo | Efecto |
| --- | --- |
| `gate.svg` | Noise Gate |
| `comp.svg` | Compresor |
| `drive.svg` | Overdrive |
| `distortion.svg` | Distortion |
| `eq.svg` | EQ 3 bandas |
| `chorus.svg` | Chorus |
| `delay.svg` | Delay |
| `reverb.svg` | Reverb |
| `amp.svg` | Amp · Clean (NAM) |
| `cab.svg` | Cabinet 4x12 (IR) |
| `fuzz.svg` | Fuzz (firma de Garaje 91) |
| `bitcrush.svg` | Bitcrusher (firma de Chip 8) |

- Son archivos autocontenidos (sin fuentes, sin scripts, sin recursos externos) con `role="img"` y `<title>`; la UI los usa como decorativos (`alt=""`) porque el nombre siempre está en texto.
- En el prototipo se muestran como un «recorte de papel» en las tarjetas de pedal (temas Garaje 91 y Fotocopia, donde se aplica el filtro blanco y negro) y en el inspector; en Chip 8 se usan los sprites pixelados 8×8 dibujados en el SVG en línea.
- Licencia: GPL-3.0-or-later, igual que el resto del proyecto.
