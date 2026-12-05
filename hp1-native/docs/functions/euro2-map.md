# Mapa de funciones de `EURO2.GAM` (SLES-03663)

Generado el 2026-11-15 con:

- Ghidra **12.2** (`/opt/ghidra`).
- Extensión `lab313ru/ghidra_psx_ldr` **2026.11.08** (Ghidra 12.2).
- Loader **PSX Executables Loader**, lenguaje `PSX:LE:32:default`.
- Entrada: `local/extracted/EURO2.GAM` (SHA-256
  `90f672277592d3b66d34e14c4820df140769b8d582f35fa3e8783bc5aefd5025`).
- Salida: [`generated/symbols/euro2-functions.csv`](../../generated/symbols/euro2-functions.csv).

## Resultados

| Métrica | Valor |
|---|---:|
| Funciones totales | 1.197 |
| Rango de juego (`0x10000..0x5B2AF`) | 556 |
| Rango SDK/PSY-Q (`>= 0x5B2B0`) | 640 |
| Nombres SDK reconocidos | 554 |
| Funciones de 1 byte (posibles datos) | 154 |
| Entry (`start`) | `0x5B274`, 192 bytes |

El loader carga el PS-X EXE en `0x00010000` (sin el bit KSEG0). Para obtener la
dirección KSEG0: `0x80000000 + addr`. Para el offset de archivo:
`0x800 + (addr - 0x10000)`.

### PSY-Q identificado (muestra)

`PadEnableCom` `0x5B38C`, `printf` `0x5B4AC`, `SetDefDrawEnv` `0x5B4DC`,
`VSync` `0x5B59C`, `sprintf` `0x5B7AC`, `VSYNC_OBJ_*`, `SPRINTF_OBJ_*`.
La extensión aplica las firmas `.gdt` de PSY-Q; las funciones sin firma quedan
como `FUN_*`.

## Comparación con las notas PAL

Las notas `wericool/hp1-ps1-reverse-notes` describen `EURO1.GAM`
(`SLES-03662`) con 561 funciones en `0x10000..0x5B2AF`. Esta copia
(`EURO2.GAM`, `SLES-03663`) tiene 556 funciones en ese rango. Las primeras
direcciones coinciden (0x10000, 0x10268, 0x103F0, …), pero **no todas**: 98
coincidencias exactas y la mayoría de las restantes difieren en +4 bytes o
más. Las direcciones de las notas no se reutilizan sin verificar.

## Comparación con PS1Recomp

`ps1Analyzer` sobre el mismo `EURO2.GAM` detecta:

- 1.556 funciones totales;
- 1.453 de juego;
- 103 PSY-Q;
- 25 stubs;
- 8 passthroughs;
- 1.515 funciones recompiladas.

Ghidra y el analizador de PS1Recomp no coinciden: el analizador hace un barrido
más agresivo y detecta funciones que Ghidra fusiona o no marca. Para el port se
usan **ambas** fuentes: Ghidra para navegar/decompilar y el config del
recompilador para generar código. Ninguna es "la verdad" por sí sola.

## Reproducir

```bash
tools/ghidra/analyze.sh
```

El proyecto Ghidra y el log quedan en `local/` (ignorados). El CSV solo contiene
direcciones, nombres y tamaños; no contiene bytes del juego.

## Limitaciones

- `FUN_*` son nombres automáticos, no confirmados.
- Los límites de función pueden fusionar o dividir código; el analizador de
  PS1Recomp encontró 1.556 funciones frente a 1.197 de Ghidra.
- 154 funciones de 1 byte son probablemente datos rotulados como código.
- Los warnings de decompilación sobre `ram:0007C808`, `ram:0007D2C4`, etc.
  indican datos no resueltos; no impiden el análisis, pero deben revisarse.
- El mapa no prueba comportamiento: la validación es la fase 2.
