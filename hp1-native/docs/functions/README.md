# Fichas de funciones

Cada función analizada se documenta aquí con el formato de abajo. No se marca
una función como "portada" sin evidencia y prueba.

## Plantilla

```markdown
# 0x0005B274 — <nombre propuesto>

### Identificación
- Dirección:
- Nombre actual:
- Nombre propuesto:
- Versión del ejecutable (serial + SHA-256):
- Nivel de confianza: alto / medio / bajo

### Evidencia
- Llamadores:
- Funciones llamadas:
- Variables globales:
- Registros de entrada/salida:
- Memoria leída:
- Memoria escrita:
- APIs PSY-Q:
- GPU/GTE/SPU/CD-ROM:
- Evidencia del ensamblador (instrucciones clave):

### Comportamiento probable
Descripción sin ocultar incertidumbre. Separar "observado" de "hipótesis".

### Riesgos
- Tipos dudosos:
- Alineación:
- Punto fijo:
- Desbordamientos:
- Temporización:
- Efectos secundarios:
- Dependencias desconocidas:

### Implementación propuesta
Solo si hay evidencia suficiente. Indicar si es recompilada o reimplementada.

### Validación
Caso reproducible: entradas, estado inicial, salida esperada y comparación
contra el original. Enlazar la traza en `traces-private/` (no versionada).
```

## Mapa actual

- [`euro2-map.md`](euro2-map.md): 1.197 funciones de `EURO2.GAM` exportadas con
  Ghidra 12.2 + `ghidra_psx_ldr` 2026.11.08.
- CSV: [`generated/symbols/euro2-functions.csv`](../../generated/symbols/euro2-functions.csv).
- 556 funciones en el rango de juego, 640 en SDK/PSY-Q; entry `0x5B274`.
- Los nombres `FUN_*` son automáticos y no confirmados.

## Índice

| Dirección | Versión | Nombre | Estado | Confianza |
|---|---|---|---|---|
| — | — | — | — | — |

Se irá llenando en la fase 1. Las direcciones de las notas PAL (`EURO1.GAM`)
no se copian a esta tabla sin verificarlas contra `EURO2.GAM` o `US.GAM`.

## Reglas

- Una función con `stub` debe indicar dirección, motivo y prueba pendiente.
- No se traducen tipos de Ghidra sin revisar el ensamblador.
- No se sustituye punto fijo por `float` sin una comparación registrada.
- Las diferencias PAL/NTSC se anotan en la ficha, no en un comentario suelto.
