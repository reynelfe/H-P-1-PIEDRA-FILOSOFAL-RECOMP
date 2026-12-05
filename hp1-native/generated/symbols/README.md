# Símbolos generados

| Archivo | Contenido | Procedencia |
|---|---|---|
| `euro2-functions.csv` | 1.197 funciones de `EURO2.GAM` | Ghidra 12.2 + `ghidra_psx_ldr` 2026.11.08 |

## Columnas

| Columna | Significado |
|---|---|
| `address` | dirección de entrada (sin KSEG0; `0x80000000 + addr` para RAM) |
| `name` | nombre de Ghidra o de la firma PSY-Q |
| `size` | bytes del cuerpo según Ghidra |
| `thunk` | función thunk |
| `external` | símbolo externo |
| `default_name` | `true` si es `FUN_*`/`LAB_*` (nombre automático) |

## Regenerar

```bash
tools/ghidra/analyze.sh
```

El CSV no contiene bytes del juego: solo direcciones, nombres y tamaños. El
proyecto Ghidra, el ejecutable y el log viven en `local/` y están ignorados.

## Advertencia

`FUN_*` no es un nombre confirmado. Los recuentos de Ghidra y del analizador
de PS1Recomp difieren (1.197 frente a 1.556 funciones); ver
[`docs/functions/euro2-map.md`](../../docs/functions/euro2-map.md).
