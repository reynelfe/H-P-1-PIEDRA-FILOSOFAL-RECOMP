#!/usr/bin/env bash
# Ciclo de bring-up del loader de HP1 con PS1Recomp.
# Uso: ./ps1recomp/build_loader.sh [extra_addr...]
# Los artefactos viven en local/ps1recomp/build y local/artifacts
# (locales, no versionados). No se usan directorios temporales.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VENDOR="$ROOT/local/vendor/ps1-recomp"
OUT="$ROOT/local/ps1recomp/build"
ANALYZER="$VENDOR/build/ps1Analyzer/ps1Analyzer"
RECOMP="$VENDOR/build/ps1Recomp/ps1Recomp"
RUNTIME="$VENDOR/build/ps1Runtime/ps1Runtime"
BASE_FUNCS=(0x1048B8 0x104258 0x104A3C)

# Ejecutable del loader extraído de la copia del usuario. `hp1-disc extract
# --what files` deja `SLES_036.63` en local/extracted/; también se acepta la
# copia histórica local/ps1recomp/SLES_036.63.boot.exe.
EXE="${HP1_BOOT_EXE:-}"
if [ -z "$EXE" ]; then
  for candidate in "$ROOT/local/extracted/SLES_036.63" \
                   "$ROOT/local/ps1recomp/SLES_036.63.boot.exe"; do
    if [ -f "$candidate" ]; then EXE="$candidate"; break; fi
  done
fi
if [ -z "$EXE" ] || [ ! -f "$EXE" ]; then
  echo "falta el ejecutable del loader; extrae SLES_036.63 con hp1-disc o" >&2
  echo "define HP1_BOOT_EXE=/ruta/al/SLES_036.63" >&2
  exit 1
fi

mkdir -p "$OUT"
ARGS=()
for a in "${BASE_FUNCS[@]}" "$@"; do ARGS+=(--add-func "$a"); done

"$ANALYZER" "$EXE" "$OUT/loader.toml" "${ARGS[@]}" > "$OUT/analyzer_loader.log" 2>&1

# LoadImage del loader: el recompilado usa un RECT en la pila que el frame
# de VSync pisa antes del clamp (w/h -> 0x0).  Es la funcion PsyQ estandar;
# HLE-la evita la pila y sube la imagen directamente a GP0.
cat >> "$OUT/loader.toml" <<'EOF'

[[hle_functions]]
subsystem = "Graphics"
hle = true
stub_type = "stub"
library = "libgpu"
name = "libgpu_LoadImage"
address = "0x00102E44"
EOF

# Reader del loader: su anillo de CD no recibe los datos (d898=0).  LEGAL.IMG
# es un fichero ISO normal; el HLE lo copia directo al buffer del guest.
cat >> "$OUT/loader.toml" <<'EOF'

[[hle_functions]]
subsystem = "Other"
hle = true
stub_type = "stub"
library = "hp1"
name = "hp1_loader_read"
address = "0x001007E0"
EOF

python3 - "$ROOT" "$OUT" "$EXE" <<'PY'
import re, sys, tomllib, os
root, out, boot = sys.argv[1], sys.argv[2], sys.argv[3]
src = open(f"{out}/loader.toml").read().splitlines()
pure = {"libcd__cmp", "libcd_CdPosToInt", "libcd_CdIntToPos"}

def flush(b):
    if not b:
        return
    text = "\n".join(b)
    if 'library = "libcd"' in text:
        m = re.search(r'name = "([^"]+)"', text)
        name = m.group(1) if m else ""
        if name not in pure:
            text = (text.replace("hle = false", "hle = true")
                        .replace('stub_type = "recompile"', 'stub_type = "stub"')
                        .replace('stub_type = "passthrough"', 'stub_type = "stub"'))
    if 'address = "0x00104AA0"' in text:
        text = text.replace('name = "libcd_CdDataCallback"',
                            'name = "libcd_CdReadCallback"')
    print(text)

block = []
for line in src:
    if line.startswith("[[") and block:
        flush(block)
        block = [line]
    else:
        block.append(line)
flush(block)

# Rebuild text after transform and patch loader path.
import io
buf = io.StringIO()
# redo transform capturing into buf
block = []
def flush2(b):
    if not b:
        return
    text = "\n".join(b)
    if 'library = "libcd"' in text:
        m = re.search(r'name = "([^"]+)"', text)
        name = m.group(1) if m else ""
        if name not in pure:
            text = (text.replace("hle = false", "hle = true")
                        .replace('stub_type = "recompile"', 'stub_type = "stub"')
                        .replace('stub_type = "passthrough"', 'stub_type = "stub"'))
    if 'address = "0x00104AA0"' in text:
        text = text.replace('name = "libcd_CdDataCallback"',
                            'name = "libcd_CdReadCallback"')
    buf.write(text + "\n")
for line in src:
    if line.startswith("[[") and block:
        flush2(block)
        block = [line]
    else:
        block.append(line)
flush2(block)
loader = buf.getvalue()
lines = loader.splitlines()
for i in range(len(lines) - 1, -1, -1):
    if lines[i].startswith("path = "):
        lines[i] = f'path = "{boot}"'
        break
loader = "\n".join(lines) + "\n"
_cfg = f"{out}/hp1_recomp4.toml"
if not os.path.exists(_cfg):
    _alt = os.path.join(root, "ps1recomp/hp1_recomp4.toml")
    if os.path.exists(_alt):
        _cfg = _alt
if not os.path.exists(_cfg):
    raise SystemExit(
        "falta hp1_recomp4.toml: regenera con ps1Analyzer EURO2.GAM <ruta>"
    )
a = tomllib.load(open(_cfg, "rb"))

# libpad: el state machine por timer/SIO no corre en este runtime.  El puerto
# se marca conectado solo cuando PadGetState != 0 y PadState == 7, así que
# ambas funciones se resuelven por HLE y main_host inyecta los botones en el
# struct del puerto (0x78CDC + 6).
_pad_hle = (
    (0x5D3CC, "hp1_pad_state"),
    (0x5D2CC, "hp1_pad_state2"),
)
_hle_funcs = a.setdefault("hle_functions", [])
for _addr, _name in _pad_hle:
    if not any(int(h["address"], 16) == _addr for h in _hle_funcs):
        _hle_funcs.append({
            "subsystem": "Pad",
            "hle": True,
            "stub_type": "stub",
            "library": "hp1",
            "name": _name,
            "address": f"0x{_addr:08X}",
        })

pairs = sorted({(int(f["address"], 16), int(f.get("size", 0)))
                for f in a["functions"] if int(f.get("size", 0)) > 0})
# Las funciones que se resuelven por HLE no deben recompilarse: al quitarlas
# de la lista, las llamadas quedan como `func_XXXX` y fix_overlay_names las
# convierte en psyq_dispatch (misma ruta que 0x58B18 y compañía).
_pad_addrs = {addr for addr, _ in _pad_hle}
pairs = [p for p in pairs if p[0] not in _pad_addrs]
funcs = [p[0] for p in pairs]
sizes = [p[1] for p in pairs]
# El analizador parte sprintf y deja el bucle en 0x5B814.  Sin entrada en la
# tabla de funciones, `recomp_dispatch(0x5B814)` no encuentra destino y el
# sprintf termina sin formatear.  Se registra como funcion propia.
if 0x5B814 not in funcs:
    funcs.append(0x5B814)
    sizes.append(0x7E4)
    order = sorted(range(len(funcs)), key=lambda i: funcs[i])
    funcs = [funcs[i] for i in order]
    sizes = [sizes[i] for i in order]

# 0x42CCC: el salto directo 0x42FB4 -> 0x4303C cruza la frontera que el
# analizador puso en 0x42FF0.  Se emite un cuerpo extendido (0x808) para que
# 0x4303C, 0x432C0 y 0x43410 sean etiquetas internas.  No se borran 0x42FF0
# ni 0x43404: siguen en la tabla porque hay llamadas que entran por su inicio.
_size_overrides = {0x42CCC: 0x808}
for _i, _addr in enumerate(funcs):
    if _addr in _size_overrides:
        sizes[_i] = _size_overrides[_addr]

hle_extra = """[[hle_functions]]
subsystem = "CD-ROM"
hle = true
stub_type = "stub"
library = "libcd"
name = "libcd_CdInit"
address = "0x00104AF0"

[[hle_functions]]
subsystem = "VSync"
hle = true
stub_type = "stub"
library = "libetc"
name = "libetc_VSync"
address = "0x00105B20"

"""
combined = (loader + hle_extra + '\n[[overlays]]\nname = "EURO2"\nbinary_path = "'
            + os.path.join(root, "local/extracted/EURO2.GAM")
            + '"\nram_base = 65536\nsize = 430080\nfunctions = [\n'
            + ",\n".join(map(str, funcs)) + "\n]\nsizes = [\n"
            + ",\n".join(map(str, sizes)) + "\n]\n")
open(f"{out}/combined.toml", "w").write(combined)
def overlay_hle_entry(h):
    addr = int(h["address"], 16)
    name = h.get("name", "")
    if addr == 0x5C05C:
        name = "libcd_CdReadCallback"
    return addr, name

hle = [overlay_hle_entry(h)
       for h in a.get("hle_functions", []) if h.get("hle")]
open(f"{out}/hle_map.tsv", "w").write(
    "\n".join(f"{hex(x)}\t{n}" for x, n in hle) + "\n")
# sprintf del overlay: se resuelve con HLE (el recompilado pierde el control
# en sus saltos internos).
with open(f"{out}/hle_map.tsv", "a") as _f:
    _f.write("0x5b7ac\tlibc_sprintf\n")
libcd = [overlay_hle_entry(h)
         for h in a.get("hle_functions", []) if h.get("library") == "libcd"]
open(f"{out}/libcd_map.tsv", "w").write(
    "\n".join(f"{hex(x)}\t{n}" for x, n in libcd) + "\n")
print(f"loader+overlay config: {len(funcs)} overlay funcs, {len(hle)} HLE, "
      f"{len(libcd)} libcd")
PY

"$RECOMP" "$OUT/combined.toml" "$OUT/recompiled.cpp" > "$OUT/recomp.log" 2>&1
python3 "$ROOT/ps1recomp/fix_overlay_names.py" \
  "$OUT/recompiled.cpp" "$OUT/recompiled_fixed.cpp" "$OUT/hle_map.tsv" \
  "$OUT/libcd_map.tsv"

cp "$OUT/recompiled_fixed.cpp" "$VENDOR/ps1Runtime/src/recompiled_out.cpp"
cmake --build "$VENDOR/build" -j8 --target ps1Runtime > "$OUT/runtime_build.log" 2>&1

# El runtime resuelve las rutas relativas del TOML contra su CWD: se lanza
# desde hp1-native para que `local/extracted/...` y `memcards/` funcionen.
(
  cd "$ROOT"
  PS1_DISPATCH_PERMISSIVE=1 \
  PS1_VRAM_DUMP_PATH="$OUT/vram.ppm" \
  PS1_PACING_LOG="$OUT/pacing.log" \
  timeout 20s "$RUNTIME" --config "$ROOT/ps1recomp/hp1_runtime_loader.toml" \
    > "$OUT/runtime.log" 2>&1 || true
)

echo "--- resumen ---"
grep -E "CD timeout|Unknown target|Starting emulation|VRAM-DUMP|clocks" "$OUT/runtime.log" | tail -20 || true
grep -c "Unknown target" "$OUT/runtime.log" || true
