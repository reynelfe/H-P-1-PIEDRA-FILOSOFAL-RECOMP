#!/usr/bin/env python3
"""Diff fino de la zona 0x87E00-0x88000 al pulsar izquierda."""
from __future__ import annotations

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ps1play import Player  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DIR = os.path.join(ROOT, "local/ps1recomp/build/dbg/ps1diff_focus")


def hashes(p: Player, lo: int, hi: int, step: int) -> dict[int, int]:
    return {a: p.hash(a, step) for a in range(lo, hi, step)}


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
        lo, hi, step = 0x87E00, 0x88000, 0x10
        before = hashes(p, lo, hi, step)
        p.advance(1830)
        p.press("left")
        p.advance(1860)
        after = hashes(p, lo, hi, step)
        changed = [a for a in before if before[a] != after[a]]
        print(f"bloques cambiados: {len(changed)}")
        for a in changed:
            print(f"  0x{a:05X}  {before[a]:016X} -> {after[a]:016X}")
            print(f"    before={p.peek(a):08X} after={p.peek(a):08X}")
        p.state()
    finally:
        p.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
