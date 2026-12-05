#!/usr/bin/env python3
"""Extrae los bloques ScriptData (ASL) de un WAD de HP1.

Puente local sobre el toolkit MIT OverSurge/PS1-Argonaut-Reverse. El toolkit
no se versiona; se clona en `local/vendor/PS1-Argonaut-Reverse` (ignorado).
Los scripts extraídos son datos del juego y se escriben en `local/` (ignorado).

Uso:
    python3 tools/hp1-asl/extract_scripts.py <wad> <salida>

Requisitos:
    local/venv/bin/pip install -r local/vendor/PS1-Argonaut-Reverse/requirements.txt
"""
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TOOLKIT = Path(
    os.environ.get(
        "PS1_ARGONAUT_TOOLKIT", ROOT / "local" / "vendor" / "PS1-Argonaut-Reverse"
    )
)
if not TOOLKIT.exists():
    print(
        "error: no se encuentra el toolkit MIT en "
        f"{TOOLKIT}\n"
        "clónalo con:\n"
        "  git clone --depth 1 https://github.com/OverSurge/PS1-Argonaut-Reverse "
        "local/vendor/PS1-Argonaut-Reverse",
        file=sys.stderr,
    )
    raise SystemExit(2)

sys.path.insert(0, str(TOOLKIT))

try:
    from ps1_argonaut.configuration import Configuration, G  # noqa: E402
    from ps1_argonaut.files.WADFile import WADFile  # noqa: E402
except ModuleNotFoundError as exc:
    print(
        "error: faltan dependencias del toolkit "
        f"({exc.name}). Usa el venv:\n"
        "  local/venv/bin/pip install -r "
        "local/vendor/PS1-Argonaut-Reverse/requirements.txt\n"
        "  local/venv/bin/python tools/hp1-asl/extract_scripts.py ...",
        file=sys.stderr,
    )
    raise SystemExit(3)


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__)
        return 1
    wad_path = Path(sys.argv[1])
    out = Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)

    conf = Configuration(G.HARRY_POTTER_1_PS1, ignore_warnings=True, debug=False)
    try:
        wad = WADFile(wad_path.stem, data=wad_path.read_bytes())
        wad.parse(conf)
    except Exception as exc:  # diagnóstico del toolkit, no ocultar el fallo
        print(f"error al parsear {wad_path.name}: {exc}", file=sys.stderr)
        raise

    print("WAD:", wad_path.name)
    print("secciones:", [k.decode("latin1") for k in wad.keys()])
    scripts = wad.scripts or []
    print("scripts:", len(scripts))
    for i, script in enumerate(scripts):
        data = script.data
        (out / f"{wad_path.stem}_{i:03d}.asl").write_bytes(data)
        words = len(data) // 4
        head = data[:16].hex()
        first = int.from_bytes(data[:4], "little") if len(data) >= 4 else 0
        print(
            f"  [{i:03d}] {len(data):8d} bytes  {words:6d} palabras  "
            f"head={head}  first_opcode=0x{first & 0xFFFF:04X} imm={first >> 16}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
