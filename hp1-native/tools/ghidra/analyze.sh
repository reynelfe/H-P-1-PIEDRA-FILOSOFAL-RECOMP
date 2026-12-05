#!/usr/bin/env bash
# Importación reproducible de EURO2.GAM en Ghidra (PS-X EXE) y exportación
# de funciones a CSV. No copia datos del juego al repositorio: el proyecto
# Ghidra vive en local/ (ignorado por Git).
#
# Uso:
#   tools/ghidra/analyze.sh [ejecutable] [salida.csv] [directorio_proyecto]
#
# Requiere:
#   - Ghidra en /opt/ghidra (o GHIDRA_HOME)
#   - extensión ghidra_psx_ldr instalada en el usuario de Ghidra
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
GHIDRA="${GHIDRA_HOME:-/opt/ghidra}"
EXE="${1:-$ROOT/local/extracted/EURO2.GAM}"
OUT="${2:-$ROOT/generated/symbols/euro2-functions.csv}"
PROJ="${3:-$ROOT/local/ghidra-project}"
LOG="$ROOT/local/ghidra-analysis.log"

if [[ ! -x "$GHIDRA/support/analyzeHeadless" ]]; then
  echo "error: no se encuentra analyzeHeadless en $GHIDRA" >&2
  exit 1
fi
if [[ ! -f "$EXE" ]]; then
  echo "error: no existe el ejecutable $EXE" >&2
  echo "extrae primero con: tools/hp1-disc extract ... --what files" >&2
  exit 1
fi

mkdir -p "$(dirname "$OUT")" "$PROJ"
echo "Ghidra:   $GHIDRA"
echo "Entrada:  $EXE"
echo "Salida:   $OUT"
echo "Proyecto: $PROJ"

exec "$GHIDRA/support/analyzeHeadless" "$PROJ" HP1 \
  -import "$EXE" \
  -overwrite \
  -scriptPath "$ROOT/tools/ghidra" \
  -postScript ExportSymbols.java "$OUT" \
  -analysisTimeoutPerFile 1800 \
  -log "$LOG"
