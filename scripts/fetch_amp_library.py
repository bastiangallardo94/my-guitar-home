#!/usr/bin/env python3
"""Descarga la biblioteca abierta de 20 amplis NAM + gabinetes IR.

Fuentes:
  - Modelos NAM: https://github.com/pelennor2170/NAM_models (GPL-3.0)
  - IRs: https://github.com/Tinkercaster/tonetinkerer/tree/main/assets/irs
    (MIT; 4x12 British y 4x12 Modern son grabaciones CC0 de Jester Dyne)

Los archivos se guardan en public/amps/ y el manifiesto en public/amps/manifest.json.
El script es idempotente: no vuelve a descargar un archivo si ya existe y su
SHA-256 coincide.
"""
from __future__ import annotations

import hashlib
import json
import pathlib
import sys
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "public" / "amps"

NAM_BASE = "https://raw.githubusercontent.com/pelennor2170/NAM_models/main/"
IR_BASE = "https://raw.githubusercontent.com/Tinkercaster/tonetinkerer/main/assets/irs/"

IRS = {
    "2x12_open": {
        "file": "2x12_open.wav",
        "name": "2x12 Open",
        "desc": "2x12 abierto, brillante y aireado",
        "source": "ToneTinkerer (MIT)",
        "license": "MIT",
    },
    "1x12_vintage": {
        "file": "1x12_vintage.wav",
        "name": "1x12 Vintage",
        "desc": "1x12 vintage, medio y cálido",
        "source": "ToneTinkerer (MIT)",
        "license": "MIT",
    },
    "4x12_british": {
        "file": "4x12_british.wav",
        "name": "4x12 British",
        "desc": "4x12 británico tipo Greenback con SM57 (Emerald Pack)",
        "source": "Jester Dyne Productions / ToneTinkerer (CC0 1.0)",
        "license": "CC0-1.0",
    },
    "4x12_closed": {
        "file": "4x12_closed.wav",
        "name": "4x12 Closed",
        "desc": "4x12 cerrado, graves firmes y proyectados",
        "source": "ToneTinkerer (MIT)",
        "license": "MIT",
    },
    "4x12_modern": {
        "file": "4x12_modern.wav",
        "name": "4x12 Modern",
        "desc": "4x12 moderno tipo V30 con condensador (Brutal Pack, IR 9)",
        "source": "Jester Dyne Productions / ToneTinkerer (CC0 1.0)",
        "license": "CC0-1.0",
    },
}

# Los 20 amplis más usados en guitarra eléctrica (capturas NAM de la comunidad).
AMPS = [
    ("fender-twin-reverb", "Fender Twin Reverb", "Clean americano",
     "El clean de válvulas más famoso: enormes graves, brillo cristalino y mucho headroom.",
     ["clean", "fender", "válvulas"], "Tim R Fender TwinVerb Norm Bright.nam", "2x12_open",
     "Tim R", "clean", 17.0),
    ("vox-ac15", "Vox AC15 Top Boost", "Chime británico",
     "El sonido Beatle: campana brillante, medios vivos y crunch de válvulas EL84.",
     ["británico", "chime", "válvulas"], "Phillipe P VOXAC15-TopBoost.nam", "1x12_vintage",
     "Phillipe P", "clean", 2.5),
    ("marshall-jcm900", "Marshall JCM900 50W", "Rock británico",
     "El caballo de batalla de los 90: crunch apretado y un canal lead con mucho empuje.",
     ["británico", "rock", "crunch"], "Tim R JCM90050WDualVerbCHAG6.nam", "4x12_british",
     "Tim R", "crunch", 3.5),
    ("marshall-jcm2000", "Marshall JCM2000 DSL", "Crunch británico",
     "Doble canal clásico de los 2000: crunch mordiente y leads fluidos con medios presentes.",
     ["británico", "rock", "crunch"], "Tim R JCM2000 Crunch.nam", "4x12_british",
     "Tim R", "crunch", -9.0),
    ("marshall-jvm410", "Marshall JVM410H", "High gain británico",
     "La navaja suiza británica: desde crunch hasta high gain moderno con mucha dinámica.",
     ["británico", "high gain", "rock"], "Phillipe P JVM-OD1-GR-NoDrive-ESR0,015.nam", "4x12_british",
     "Phillipe P", "high-gain", 3.5),
    ("peavey-5150", "Peavey 5150 Block Letter", "Metal / hard rock",
     "El bloque letra de Van Halen: saturación salvaje, palm mutes gigantes y leads cantados.",
     ["metal", "high gain", "5150"], "Helga B 5150 BlockLetter - NoBoost.nam", "4x12_modern",
     "Helga B", "high-gain", 6.5),
    ("peavey-6505-plus", "Peavey 6505+", "Metal moderno",
     "La evolución del 5150: distorsión densa de canal rojo para metalcore y metal moderno.",
     ["metal", "high gain", "6505"], "Helga B 6505+ Red ch - NoBoost.nam", "4x12_modern",
     "Helga B", "high-gain", 2.0),
    ("evh-5150-iii", "EVH 5150 III (Blue)", "High gain versátil",
     "Canal azul del 5150 III: gain moderno con más definición y ataque que el original.",
     ["metal", "high gain", "evh"], "Helga B III Blue - NoBoost.nam", "4x12_modern",
     "Helga B", "high-gain", 4.5),
    ("mesa-mark-iv", "Mesa/Boogie Mark IV", "Lead americano",
     "El lead líquido de los 90: medios ricos, compresión de válvula y sustain infinito.",
     ["lead", "mesa", "rock"], "Roman A LT_MESA_MARKIV_1.nam", "4x12_closed",
     "Roman A", "lead", -8.5),
    ("orange-rockerverb", "Orange Rockerverb", "Doom / stoner",
     "Graves redondos, distorsión fuzzosa y un gruñido que llena cualquier riff lento.",
     ["stoner", "doom", "rock"], "Tom C Axe FX 2 Orange Rockerverb.nam", "4x12_closed",
     "Tom C", "crunch", -0.5),
    ("engl-savage", "ENGL Savage", "Metal europeo",
     "High gain alemán quirúrgico: saturación ajustada, rápidos palm mutes y mucha claridad.",
     ["metal", "high gain", "engl"], "Tom C Axe FX 2 Engl Savage.nam", "4x12_modern",
     "Tom C", "high-gain", 5.5),
    ("friedman-dirty-shirley", "Friedman Dirty Shirley", "Crunch boutique",
     "Un Fender modificado estilo plexi: crunch cálido y dinámico que limpia con el volumen.",
     ["boutique", "crunch", "rock"], "Sascha S DirtyShirleyMini_crunch_G6.nam", "4x12_british",
     "Sascha S", "crunch", -8.5),
    ("laney-gh100s", "Laney GH100S", "Rock de los 90",
     "El empuje británico de los 90: medios agresivos y crunch que corta en la mezcla.",
     ["británico", "rock", "crunch"], "Phillipe P LaneyGH100S-Hi-MidGain-ESR0,003.nam", "4x12_british",
     "Phillipe P", "crunch", -6.5),
    ("jet-city", "Jet City (Soldano)", "Crunch / lead",
     "Diseño de Mike Soldano asequible: crunch cremoso y leads con sustain fácil de tocar.",
     ["rock", "lead", "soldano"], "Tim R Jet City G6.nam", "4x12_closed",
     "Tim R", "crunch", -1.0),
    ("splawn-pro-mod", "Splawn Pro Mod", "Plexi modificado",
     "Un Marshall hot-rodded con más gain y ataque: perfecto para hard rock y hair metal.",
     ["rock", "high gain", "plexi"], "Tim R Splawn Pro Mod 1st Gear - G12.nam", "4x12_british",
     "Tim R", "high-gain", -3.5),
    ("magnatone-super59", "Magnatone Super 59 MKII", "Clean / edge boutique",
     "Vibrato de época y un clean con cuerpo: el sonido de los 50 con un toque moderno.",
     ["clean", "boutique", "vintage"], "Tim R Magnatone Super 59 Mkii Ch1 Norm.nam", "2x12_open",
     "Tim R", "clean", 3.0),
    ("sovtek-mig50", "Sovtek MIG-50", "Crunch ruso",
     "Clon soviético del Bassman: crunch robusto y un clean con mucha personalidad.",
     ["crunch", "vintage", "rock"], "Mikhail K Sovtek MIG50.nam", "2x12_open",
     "Mikhail K", "crunch", 2.5),
    ("ceriatone-king-kong", "Ceriatone King Kong (60s)", "Plexi / Dumble",
     "El canal 60s del King Kong: crunch tipo plexi con medios dulces y gran respuesta al toque.",
     ["boutique", "plexi", "crunch"], "George B Ceriatone King Kong Channel 1 60s mode.nam", "4x12_british",
     "George B", "crunch", -0.5),
    ("yerasov-meshuggah", "Yerasov Meshuggah", "Metal extremo",
     "Gain extremo y graves controlados para riffs de metal moderno y djent.",
     ["metal", "extremo", "djent"], "Roman A YERASOV_MESHUGGAH.nam", "4x12_modern",
     "Roman A", "high-gain", -2.5),
    ("bugera-333", "Bugera 333", "Metal versátil",
     "Tres canales con mucha ganancia: crunch y lead densos sin perder definición.",
     ["metal", "high gain", "versátil"], "Phillipe P Bug333-Lead-NoDrive-ESR0,004.nam", "4x12_closed",
     "Phillipe P", "high-gain", 1.0),
]


def sha256(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


def download(url: str, dest: pathlib.Path, expected_sha: str | None = None) -> str:
    dest.parent.mkdir(parents=True, exist_ok=True)
    if dest.exists():
        digest = sha256(dest)
        if expected_sha is None or digest == expected_sha:
            return digest
    print(f"descargando {dest.relative_to(ROOT)} …", flush=True)
    req = urllib.request.Request(url, headers={"User-Agent": "my-guitar-home/amp-library"})
    with urllib.request.urlopen(req, timeout=120) as resp:
        data = resp.read()
    dest.write_bytes(data)
    return sha256(dest)


def main() -> int:
    manifest = {
        "version": 1,
        "source": {
            "nam": "https://github.com/pelennor2170/NAM_models",
            "ir": "https://github.com/Tinkercaster/tonetinkerer/tree/main/assets/irs",
        },
        "irs": {},
        "amps": [],
    }
    for key, ir in IRS.items():
        dest = OUT / "ir" / ir["file"]
        digest = download(IR_BASE + urllib.parse.quote(ir["file"]), dest)
        manifest["irs"][key] = {
            "id": key,
            "name": ir["name"],
            "desc": ir["desc"],
            "file": f"ir/{ir['file']}",
            "source": ir["source"],
            "license": ir["license"],
            "sha256": digest,
        }
    for ident, name, style, desc, tags, nam_file, ir_key, author, family, level_db in AMPS:
        dest = OUT / "nam" / f"{ident}.nam"
        digest = download(NAM_BASE + urllib.parse.quote(nam_file), dest)
        manifest["amps"].append({
            "id": ident,
            "name": name,
            "style": style,
            "description": desc,
            "tags": tags,
            "family": family,
            "amp": f"nam/{ident}.nam",
            "ampSource": nam_file,
            "author": author,
            "levelDb": level_db,
            "ir": manifest["irs"][ir_key]["file"],
            "irId": ir_key,
            "irName": manifest["irs"][ir_key]["name"],
            "ampLicense": "GPL-3.0",
            "irLicense": manifest["irs"][ir_key]["license"],
            "sha256": digest,
        })
    (OUT / "manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(f"Biblioteca lista: {len(manifest['amps'])} amplis, {len(manifest['irs'])} IRs en {OUT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
