#!/usr/bin/env python3
"""Worker de separación de stems de My Guitar Home.

Protocolo: una línea JSON por evento en stdout (fd original). Todos los logs y
salidas de las librerías se redirigen a stderr. Uso:

  python mgh_worker.py --input work.wav --out-dir <carpeta> \
      --model-dir <modelos> --model-filename htdemucs_6s.yaml --model-id htdemucs_6s

Eventos: {"event":"progress","pct":..,"stage":".."}, {"event":"done","stems":{..}},
{"event":"error","message":".."}.
"""
import argparse
import json
import logging
import os
import re
import sys
import threading
import time
import wave
from pathlib import Path


def main() -> None:
    parser = argparse.ArgumentParser(description="Separador de stems (audio-separator)")
    parser.add_argument("--input", required=True)
    parser.add_argument("--out-dir", required=True)
    parser.add_argument("--model-dir", required=True)
    parser.add_argument("--model-filename", required=True)
    parser.add_argument("--model-id", required=True)
    args = parser.parse_args()

    # Conserva stdout original para el protocolo y manda todo lo demás a stderr.
    proto_fd = os.dup(1)
    os.dup2(2, 1)
    proto = os.fdopen(proto_fd, "w", buffering=1, encoding="utf-8")

    def emit(**event) -> None:
        try:
            proto.write(json.dumps(event, ensure_ascii=False) + "\n")
            proto.flush()
        except Exception:
            pass

    logging.basicConfig(
        level=logging.INFO,
        stream=sys.stderr,
        format="%(asctime)s %(levelname)s %(name)s: %(message)s",
    )

    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    model_dir = Path(args.model_dir)
    model_dir.mkdir(parents=True, exist_ok=True)

    try:
        emit(event="progress", pct=3.0, stage="Preparando el separador…")
        from audio_separator.separator import Separator  # import pesado (~5 s)
        import torch

        device = "cuda" if torch.cuda.is_available() else "cpu"
        try:
            with wave.open(args.input, "rb") as wf:
                duration = wf.getnframes() / max(1, wf.getframerate())
        except Exception:
            duration = 180.0

        emit(event="progress", pct=8.0, stage="Cargando modelo de separación…")
        separator = Separator(
            output_dir=str(out_dir),
            output_format="WAV",
            model_file_dir=str(model_dir),
        )
        separator.load_model(model_filename=args.model_filename)

        emit(event="progress", pct=22.0, stage="Separando pistas…")
        result = {}
        errors = []

        def run() -> None:
            try:
                result["files"] = separator.separate(args.input)
            except Exception as exc:  # se re-lanza en el hilo principal
                errors.append(exc)

        worker = threading.Thread(target=run, name="separate", daemon=True)
        worker.start()
        estimate = max(1.0, duration * (0.35 if device == "cuda" else 1.2)) + 2.0
        started = time.time()
        last_emit = 0.0
        while worker.is_alive():
            worker.join(timeout=0.35)
            now = time.time()
            if now - last_emit >= 0.45 and worker.is_alive():
                pct = 24.0 + 64.0 * min(1.0, (now - started) / estimate)
                emit(event="progress", pct=round(pct, 1), stage="Separando pistas…")
                last_emit = now
        if errors:
            raise errors[0]

        files = result.get("files") or []
        emit(event="progress", pct=92.0, stage="Guardando stems…")
        keys = ["vocals", "drums", "bass", "guitar", "piano", "other", "instrumental"]
        stems = {}
        for entry in files:
            src = Path(entry)
            if not src.is_absolute():
                src = out_dir / src
            if not src.exists():
                continue
            low = src.name.lower()
            kind = None
            for key in keys:
                if re.search(rf"\({key}\)|^{key}\b|\b{key}\b", low):
                    kind = key
                    break
            if kind is None:
                continue
            dest = out_dir / f"{kind}.wav"
            if src.resolve() != dest.resolve():
                os.replace(src, dest)
            stems[kind] = dest.name
        if not stems:
            raise RuntimeError("El separador no devolvió pistas reconocibles.")

        # Limpia archivos temporales que el separador haya podido dejar.
        allowed = {Path(v).name for v in stems.values()}
        for item in out_dir.iterdir():
            if item.is_file() and item.name not in allowed:
                try:
                    item.unlink()
                except OSError:
                    pass

        emit(event="progress", pct=99.0, stage="Listo")
        emit(
            event="done",
            stems=stems,
            durationMs=int(round(duration * 1000)),
            device=device,
            modelId=args.model_id,
        )
    except Exception as exc:
        logging.exception("Error en la separación")
        emit(event="error", message=str(exc))
        sys.exit(1)


if __name__ == "__main__":
    main()
