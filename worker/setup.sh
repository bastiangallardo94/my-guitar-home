#!/usr/bin/env bash
# Crea el entorno del worker de separación de stems con uv.
# Requiere: uv (https://docs.astral.sh/uv/), python3 y ffmpeg en el PATH.
set -euo pipefail
cd "$(dirname "$0")"

if ! command -v uv >/dev/null 2>&1; then
  echo "Falta 'uv'. Instálalo con: curl -LsSf https://astral.sh/uv/install.sh | sh" >&2
  exit 1
fi
if ! command -v ffmpeg >/dev/null 2>&1; then
  echo "Falta 'ffmpeg' en el PATH (en Arch: sudo pacman -S ffmpeg)." >&2
  exit 1
fi

uv venv .venv
uv pip install --python .venv/bin/python -r requirements.txt
mkdir -p models
echo "Worker listo en $(pwd)/.venv"
echo "Los modelos se descargan solos la primera vez que separes (en worker/models)."
echo "Ejecuta la app con: source \"\$HOME/.cargo/env\" && npm run tauri dev"
