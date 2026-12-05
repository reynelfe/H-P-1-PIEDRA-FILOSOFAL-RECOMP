#!/usr/bin/env python3
"""Diff de RAM entre dos frames con el driver lockstep.

Sirve para localizar la variable que cambia al pulsar izquierda/derecha en el
mensaje de tarjeta.  Usa `hash` por bloques para no hacer 64K `peek`.
"""
from __future__ import annotations

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ps1play import Player  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DIR = os.path.join(ROOT, "local/ps1recomp/build/dbg/ps1diff")


def hashes(p: Player, lo: int, hi: int, step: int) -> dict[int, int]:
    out: dict[int, int] = {}
    for addr in range(lo, hi, step):
        out[addr] = p.hash(addr, step)
    return out


def main() -> int:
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
        before = hashes(p, 0x80000, 0x90000, 0x200)
        p.advance(1830)
        p.press("left")
        p.advance(1860)
        after = hashes(p, 0x80000, 0x90000, 0x200)
        changed = [a for a in before if before[a] != after[a]]
        print(f"bloques cambiados: {len(changed)}")
        for a in changed:
            print(f"  0x{a:05X}  {before[a]:016X} -> {after[a]:016X}")
        p.state()
    finally:
        p.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
