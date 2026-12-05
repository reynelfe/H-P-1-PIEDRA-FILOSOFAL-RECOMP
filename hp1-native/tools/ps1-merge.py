#!/usr/bin/env python3
"""Fusiona funciones contiguas mal divididas por el analizador.

Caso 0x42CCC/0x42FF0/0x43404: Ghidra considera una sola función desde
0x42CCC; el analizador la partió y las etiquetas interiores (0x4303C,
0x43410) quedan fuera del despacho.  Se fusionan en 0x42CCC con tamaño
0x808 (hasta 0x434D4) y se eliminan los fragmentos.

Uso: python3 tools/ps1-merge.py <combined.toml> <salida.toml>
"""
from __future__ import annotations

import sys
import tomllib

DROP = {0x42FF0, 0x43404}
RESIZE = {0x42CCC: 0x808}


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__)
        return 2
    src, dst = sys.argv[1], sys.argv[2]
    cfg = tomllib.load(open(src, "rb"))
    ov = cfg["overlays"][0]
    pairs = [(int(a), int(s)) for a, s in zip(ov["functions"], ov["sizes"])]
    merged = [(a, RESIZE.get(a, s)) for a, s in pairs if a not in DROP]
    merged.sort()

    lines = open(src, encoding="utf-8").read().splitlines()
    start_f = next(i for i, l in enumerate(lines)
                   if l.startswith("functions = ["))
    end_f = next(i for i in range(start_f + 1, len(lines))
                 if lines[i].strip() == "]")
    start_s = next(i for i, l in enumerate(lines)
                   if l.startswith("sizes = ["))
    end_s = next(i for i in range(start_s + 1, len(lines))
                 if lines[i].strip() == "]")

    def block(name: str, values: list[int]) -> list[str]:
        return [f"{name} = ["] + [f"{v}," for v in values] + ["]"]

    new = (lines[:start_f] + block("functions", [a for a, _ in merged]) +
           lines[end_f + 1:start_s] + block("sizes", [s for _, s in merged]) +
           lines[end_s + 1:])
    open(dst, "w", encoding="utf-8").write("\n".join(new) + "\n")
    print(f"fusionadas; funciones overlay: {len(pairs)} -> {len(merged)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
