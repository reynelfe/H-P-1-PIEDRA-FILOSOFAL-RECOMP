#!/usr/bin/env python3
"""Añade etiquetas interiores del overlay como funciones al TOML combinado.

El despacho `recomp_dispatch` solo resuelve inicios de función.  Ciertas
llamadas/jump tables del overlay apuntan a etiquetas interiores
(`0x4303C` dentro de `0x42FF0`, `0x5E814` dentro de `0x5E7D4`, `0x60050`
dentro de `0x5FDFC`).  Este script añade esos destinos como funciones con
tamaño hasta el final de la función padre, para que el recompilador emita
cuerpos separados y el despacho los encuentre.

Uso:
  python3 tools/ps1-interior.py <combined.toml> <salida.toml>
"""
from __future__ import annotations

import sys
import tomllib

# (etiqueta, dirección final exclusiva de la función padre)
INTERIOR = [
    (0x4303C, 0x42FF0 + 1044),
    (0x5E814, 0x5E7D4 + 680),
    (0x60050, 0x5FDFC + 1248),
]


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__)
        return 2
    src, dst = sys.argv[1], sys.argv[2]
    cfg = tomllib.load(open(src, "rb"))
    if len(cfg.get("overlays", [])) != 1:
        raise SystemExit("se esperaba exactamente un overlay")
    ov = cfg["overlays"][0]
    pairs = list(zip((int(a) for a in ov["functions"]),
                     (int(s) for s in ov["sizes"])))
    present = {a for a, _ in pairs}
    added = []
    for addr, end in INTERIOR:
        if addr in present:
            continue
        if not (0x10000 <= addr < end):
            raise SystemExit(f"dirección interior inválida: 0x{addr:X}")
        pairs.append((addr, end - addr))
        added.append(addr)
    pairs.sort()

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

    new = (lines[:start_f] + block("functions", [a for a, _ in pairs]) +
           lines[end_f + 1:start_s] + block("sizes", [s for _, s in pairs]) +
           lines[end_s + 1:])
    open(dst, "w", encoding="utf-8").write("\n".join(new) + "\n")
    print(f"añadidas {len(added)} funciones interiores: "
          f"{', '.join(hex(a) for a in added)}")
    print(f"total funciones overlay: {len(pairs)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
