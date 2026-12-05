#!/usr/bin/env python3
"""Prueba a forzar el estado del segundo contexto de tarjeta (0x88318)."""
from __future__ import annotations

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ps1play import Player  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DIR = os.path.join(ROOT, "local/ps1recomp/build/dbg/ps1poke")


def main() -> int:
    value = int(sys.argv[1], 0) if len(sys.argv) > 1 else 31
    os.makedirs(DIR, exist_ok=True)
    p = Player(DIR)
    try:
        p.advance(700)
        p.press("start")
        p.advance(950)
        p.press("cross")
        p.advance(1400)
        p.press("cross")
        p.advance(1800)
        p.shot("before")
        p.state()
        print(f"poke 0x88318 <- {value}")
        p.poke(0x88318, value)
        p.advance(1900)
        p.shot(f"after_{value}")
        p.state()
        p.advance(2200)
        p.shot(f"later_{value}")
        p.state()
    finally:
        p.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
