#!/usr/bin/env bash
# Crea el entorno del worker de separación de stems con uv.
# Requiere: uv (https://docs.astral.sh/uv/), python3 y ffmpeg en el PATH.
# Variables opcionales:
#   MGH_WORKER_DEVICE=cpu|cuda   fuerza CPU o CUDA (por defecto autodetecta GPU NVIDIA)
#   MGH_WORKER_TORCH_BACKEND=... backend explícito de PyTorch para uv (cpu, cu126, auto…)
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

# Elige ruedas CPU (≈1–2 GB, sin nvidia/torch CUDA) salvo que haya GPU NVIDIA.
TORCH_BACKEND="${MGH_WORKER_TORCH_BACKEND:-}"
if [ -z "$TORCH_BACKEND" ]; then
  if [ "${MGH_WORKER_DEVICE:-}" = "cpu" ]; then
    TORCH_BACKEND="cpu"
  elif [ "${MGH_WORKER_DEVICE:-}" = "cuda" ]; then
    TORCH_BACKEND="auto"
  elif command -v nvidia-smi >/dev/null 2>&1 && nvidia-smi -L >/dev/null 2>&1; then
    TORCH_BACKEND="auto"
  else
    TORCH_BACKEND="cpu"
  fi
fi

uv venv .venv
echo "Instalando worker (PyTorch backend: $TORCH_BACKEND)…"
uv pip install --python .venv/bin/python --torch-backend "$TORCH_BACKEND" -r requirements.txt
mkdir -p models
echo "Worker listo en $(pwd)/.venv"
echo "Backend PyTorch usado: $TORCH_BACKEND. Los modelos se descargan solos la primera vez que separes (en worker/models)."
echo "Ejecuta la app con: source \"\$HOME/.cargo/env\" && npm run tauri dev"
