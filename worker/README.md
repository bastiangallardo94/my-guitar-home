# Worker de separación de stems

Sidecar de Python que usa [`audio-separator`](https://github.com/nomadkaraoke/python-audio-separator)
(PyTorch + ONNX Runtime, modelos Demucs v4) para separar el audio de una canción en pistas.
La app lo lanza como proceso hijo y se comunica por **stdout** con una línea JSON por evento;
todos los logs van a stderr y a `stems/<song_id>/worker-<model>.log`.

## Instalación

```bash
cd worker
./setup.sh
```

Requiere `uv` y `ffmpeg` en el `PATH`. Crea `worker/.venv` e instala `audio-separator` + `onnxruntime`.
`setup.sh` autodetecta si hay GPU NVIDIA (`nvidia-smi`) y usa ruedas **PyTorch CUDA** solo en ese caso;
en equipos sin GPU instala la rueda **CPU** (`--torch-backend cpu`, ~1–2 GB en vez de ~6 GB). Se puede forzar con
`MGH_WORKER_DEVICE=cpu|cuda` o `MGH_WORKER_TORCH_BACKEND=cpu|cu126|auto`.

Los pesos de los modelos **no se incluyen en el repo**: se descargan la primera vez en `worker/models/`
(`htdemucs_6s`: ~55 MB, 6 pistas; `htdemucs`: 4 pistas). Los pesos de Demucs v4 son de uso
científico/no comercial según su autor; revisa su licencia antes de distribuir la app con ellos.

## Protocolo

```
python mgh_worker.py --input work.wav --out-dir stems/<song>/<modelo> \
    --model-dir models --model-filename htdemucs_6s.yaml --model-id htdemucs_6s
```

Eventos por stdout:

```json
{"event":"progress","pct":42.0,"stage":"Separando pistas…"}
{"event":"done","stems":{"vocals":"vocals.wav","drums":"drums.wav",...},"durationMs":180000,"device":"cuda","modelId":"htdemucs_6s"}
{"event":"error","message":"..."}
```

El orquestador Rust (`crates/core/src/stems.rs`) valida los WAV, los publica de forma atómica en
`<app_data_dir>/stems/<song_id>/<modelo>/` y registra el conjunto activo en SQLite (`stem_sets`/`stem_files`).

## Variables de entorno

- `MGH_WORKER_DIR`: carpeta del worker (por defecto `worker/` junto al repo).
- `MGH_WORKER_PYTHON`: intérprete Python a usar (por defecto `worker/.venv/bin/python`).
- `MGH_MODELS_DIR`: carpeta de modelos (por defecto `worker/models`).

## Coste de arranque

El worker es de un solo uso: se lanza por separación y termina al acabar, por lo que en reposo no consume
RAM ni VRAM. El precio es que cada separación paga la importación de `audio-separator`/PyTorch y la carga
del modelo: en el equipo de desarrollo (RTX 3060) el proceso completo tardó ~5,5 s con un clip de
prueba de 8 s, de los cuales ~3–4 s son arranque/importación/carga del modelo y el resto inferencia.
Mantener un daemon persistente ahorraría ese arranque, pero retendría ~1–2 GB de RAM/VRAM
durante toda la sesión, así que se descartó a favor del worker efímero; el orquestador Rust mata el proceso
hijo si se cancela o se cierra la app.
