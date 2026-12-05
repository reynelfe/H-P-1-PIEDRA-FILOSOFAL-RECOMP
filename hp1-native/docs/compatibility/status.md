# Estado de compatibilidad

Actualizado: 2026-11-15.

> **Nota (2026-12-05):** esta matriz conserva el detalle por subsistema de
> noviembre. El estado vivo del bring-up —hitos G1–G5 cerrados, título/menú
> visibles y bloqueo del estado 3 al cargar `T1L1M007.WAD`— está en
> [`../../GOAL.md`](../../GOAL.md) y en
> [`../session-notes/2026-12-02-handoff.md`](../session-notes/2026-12-02-handoff.md).

## Versiones

| Serial | Región | Edición | Estado | Copia |
|---|---|---|---|---|
| SLES-03663 | PAL | disco (Es,It,Pt) | **identificada y completa** (260.519/260.519) | BIN/CUE local (fuente primaria) |
| SLUS-01415 | NTSC-U | PSN PS1 Classic (PSP EBOOT) | identificada; incompleta (147.136/256.146) | PBP histórico |
| SLES-03662 | PAL | disco (referencia de notas, `EURO1.GAM`) | no verificada en este equipo | no disponible |

La **copia original PAL es jugable en DuckStation** (validada el 2026-11-15).
El **port** no se declara jugable: el runtime sigue en bring-up.

## Subsistemas

| Subsistema | Estado | Evidencia |
|---|---|---|
| Identificación de disco | **implementado** | `hp1-disc identify` |
| Lector PBP/PSISOIMG | **implementado** | tests sintéticos + copia real |
| Lector BIN/CUE/ISO | **implementado** | tests sintéticos + SLES-03663 |
| ISO9660 | **implementado** | tests sintéticos + copia real |
| POTTER.DIR/DAT | **implementado** (lectura/extracción) | 202 entradas reales |
| Manifiesto JSON | **implementado** | snapshot + copia real |
| WAD (secciones) | **parcial** | tabla de secciones y scripts con puente MIT |
| Scripts ASL (extracción) | **parcial** | 9 bloques de `T1L1M000.WAD` |
| ASL decodificador/desensamblador | **implementado** | 2.139 instrucciones reales, 0 desconocidos |
| ASL VM (handlers del juego) | **pendiente** | núcleo con handlers inyectables |
| Ghidra / mapa de funciones | **implementado** | 1.197 funciones de `EURO2.GAM` |
| Firmas PSY-Q | **parcial** | 103 por PS1Recomp; 554 nombres en Ghidra |
| Recompilación (PS1Recomp) | **PoC** | 1.515 funciones → 5,8 MB C++ |
| Runtime PS1 propio del port | **no iniciado** | se usa el runtime de PS1Recomp en el PoC |
| Runtime con código HP1 | **bring-up** | G1–G5 cerrados: WAD hasta `END `, carga sin halts, geometría/texturas, título e idioma, menú navegable y prólogo. El estado 3 se bloquea al cargar `T1L1M007.WAD`; sin escena jugable. Detalle en [`../../GOAL.md`](../../GOAL.md). |
| CPU/GTE/GPU/SPU/CD-ROM | **no validado** | runtime de PS1Recomp, sin validación HP1 |
| BIOS de referencia | **local** | `scph7502.bin` reconocido por DuckStation como SCPH-7002/7502/9002 v4.1 PAL; `SCPH5502.bin` local no reconocido; no usados por PS1Recomp HLE |
| Emulador de referencia (DuckStation) | **validado** | SLES-03663 PAL; BIOS `scph7502`; logo PS/SCEE y logos WB/EA; `Game started at entry point 0x00103DE8` |
| Gameplay | **no iniciado** | — |
| Modelos/texturas/animaciones | **no iniciado** | — |

## Modos gráficos

| Modo | Estado |
|---|---|
| Fiel | diseñado |
| Mejorado | diseñado |

## Limitaciones conocidas

- El runtime arranca el loader `SLES_036.63` y ejecuta init de GPU. El
  `CD timeout` del loader se resolvió unificando `libcd` en HLE; `VSync` y
  `CdInit` se mapearon a HLE (`0x105B20`, `0x104AF0`).
- El loader real ya no da `CD timeout`: el init de CD/GPU, el anillo de 16
  sectores y los callbacks `CdRead`/`CdData` funcionan. El **root dir real
  está en LBA 22** (el 18 es el path table); `CD_newmedia` lee el PVD y el
  path table en el mismo buffer `0x114DB0`, así que el path table pisa la
  firma `CD001`. Un shim local restaura el PVD y precarga las 202 entradas de
  `POTTER.DIR`; la lectura de 4 bytes/`CD_newmedia` sigue atascada.
- `A0(0x42/0x43)` se implementaron como `firstfile`/`nextfile` ISO9660
  (`VirtualFs::findFile`); antes se redirigían a la búsqueda de memory card.
  `A0(0x1F)` es `strrchr`; el open real es `B0(0x32)`.
  `VirtualFs::readArchiveMember` lee miembros `POTTER.DIR`/`POTTER.DAT` sin
  cargar los 494 MB del DAT. El atajo `HP1_SKIP_CDINIT`/`HP1_SKIP_LOADING`
  imprime “Loaded Ok”, encuentra `EURO2.GAM` y pasa el open de `LEGAL.IMG`;
  sin embargo, `FUN_001007e0` inicia la lectura en LBA 0 (`DAT_0010d8a0` no
  queda con el valor esperado), así que la imagen/overlay no se cargan.
- El workaround de salto temprano alcanza `0x5B274`, pero el driver CD del
  overlay usa un anillo sin inicializar (`idx720=4096`) y no progresa.
- El BIOS retail no se usa en el runtime HLE; `bios/` es solo para
  PCSX-Redux/DuckStation y la comparación con psxrecomp. Para PAL, DuckStation
  reconoce `scph7502.bin`; el `SCPH5502.bin` local tiene un hash desconocido
  para su base de datos.
- La validación en DuckStation es de la **copia original**, no del port. El
  port sigue sin frame válido.
- El arranque directo de `EURO2.GAM` también ejecuta, pero sin el loader no
  hay inicialización de pila/heap/CD; VRAM negra.
- El callback de datos del loader (`func_00108724`) llama a `0x83142`, que no
  está en la tabla de despacho; se registra con `PS1_DISPATCH_PERMISSIVE=1` y
  se ignora.
- La copia NTSC-U histórica es incompleta; la PAL es la fuente válida.
- Las direcciones de las notas PAL (`EURO1.GAM`) no están verificadas contra
  `EURO2.GAM`; solo 98 coinciden exactamente.
- Ghidra y PS1Recomp discrepan en el número de funciones (1.197 frente a
  1.556); ninguna lista es completa por sí sola.
- No hay CI ejecutado en un repositorio remoto; el workflow está definido.
- No se ha validado ningún frame visual ni audio contra el original.

## Cómo actualizar este documento

Cada tarea del backlog debe cambiar una fila de `Subsistemas` y añadir la
evidencia (test, traza, captura o manifiesto) que lo justifica. Un estado
`implementado` sin evidencia es un error de documentación.
