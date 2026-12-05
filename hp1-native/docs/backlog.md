# Backlog técnico (ordenado por dependencias)

Cada tarea termina con: código, prueba, documentación y actualización de
`docs/compatibility/status.md`. Las dependencias se indican con `→`.

## Fase 0 — Herramientas de disco

> **Estado 2026-11-15:** 0.1–0.7 y 0.9 completados; 0.8 cubierto con
> `proptest` (pendiente `cargo-fuzz`). Validado contra `SLES-03663`
> (260.519/260.519 sectores, 202/202 miembros) y datos sintéticos.

| # | Tarea | Depende de | Criterio de aceptación |
|---|---|---|---|
| 0.1 | Workspace Rust + CI mínima | — | `cargo test` y `clippy -D warnings` en verde |
| 0.2 | Lector PBP + PARAM.SFO | 0.1 | identifica `SLUS01415`, sección y `STARTDAT` |
| 0.3 | Lector BIN/CUE/ISO 2048 | 0.1 | detecta 2352/2336/2048 y track de datos |
| 0.4 | ISO9660 seguro | 0.2, 0.3 | recorre directorios y lee archivos con límites |
| 0.5 | Parser POTTER.DIR/DAT | 0.4 | 202 entradas, bounds y extracción saneada |
| 0.6 | Manifiesto JSON + snapshot | 0.2–0.5 | reproducible, sin rutas absolutas |
| 0.7 | Detección de completitud | 0.4, 0.5 | marca la copia actual como incompleta |
| 0.8 | Fuzzing de parsers | 0.2–0.5 | 0 panics en 1 M de iteraciones |
| 0.9 | `hp1-disc` pulido (CLI, errores, docs) | 0.1–0.8 | uso documentado y salida legible |

## Fase 1 — Ingeniería inversa y formatos

> **Estado 2026-11-15:** 1.1, 1.2, 1.3, 1.7 y 1.10 completados; núcleo de 1.8
> completado (handlers pendientes); 1.5 parcial (scripts vía puente MIT);
> 1.4, 1.6 y 1.9 pendientes.

| # | Tarea | Depende de | Criterio |
|---|---|---|---|
| 1.1 | Importador Ghidra reproducible | 0.4 | script + instrucciones; `US.GAM` importado |
| 1.2 | Firmas PSY-Q y mapa de SDK | 1.1 | funciones SDK identificadas con confianza |
| 1.3 | Exportador de símbolos | 1.1 | CSV/JSON estable y versionado |
| 1.4 | Mapa de overlays | 1.1 | cada overlay con LBA, load addr, hash |
| 1.5 | Formato WAD | 0.5 | parser + tests sintéticos |
| 1.6 | Modelos/texturas/animaciones | 1.5 | parser + visor CLI |
| 1.7 | VM ASL: desensamblador | 1.1 | 359 opcodes documentados con estado |
| 1.8 | VM ASL: intérprete de referencia | 1.7 | tests por opcode + traza |
| 1.9 | Comparador PAL/NTSC | 1.1 | diferencias de direcciones documentadas |
| 1.10 | Validación en emulador de referencia (DuckStation) | 1.1 | copia PAL arranca con BIOS PAL; entry `0x00103DE8` confirmado |

## Fase 2 — Recompilación y harness

> **Estado 2026-11-15:** copia PAL validada en DuckStation con BIOS
> `scph7502` (entry `0x00103DE8`). 2.1 parcial: `ps1Analyzer` detecta 1.556
> funciones y `ps1Recomp` genera 1.515 funciones (5,8 MB de C++); el runtime
> compila y ejecuta. El loader real completa `LEGAL.IMG` (120 sectores) y
> salta al overlay (`Exec(DIRENTRY)` → `0x5B274`). El overlay inicializa
> heap/eventos/CD/pad y dibuja listas GPU; su init ISO no lee el root dir
> (workaround `HP1_PRELOAD_OVERLAY_DIR`). Causa raíz del bloqueo del anillo:
> el drain despachaba 32 sectores por llamada y desbordaba el anillo de 16
> (`PS1_CD_PUMP_BUDGET`, ahora 1 por defecto). Sin frame visible todavía.
> 2.2–2.6 pendientes.

| # | Tarea | Depende de | Criterio |
|---|---|---|---|
| 2.1 | PoC PS1Recomp | 1.1 | 10 funciones, GTE, VSync, overlay |
| 2.2 | PoC psxrecomp con BIOS PAL | 1.1 | mismos casos, comparación; `scph7502` (PAL reconocido) |
| 2.3 | Cierre ADR-0002 | 2.1, 2.2 | decisión + licencia + evidencias |
| 2.4 | Harness diferencial CPU/RAM | 1.3, 2.1 | casos puros en CI |
| 2.5 | Golden visual/audio | 2.4 | tolerancias y primeras capturas |
| 2.7 | Traza del loader en emulador de referencia | 2.1 | DuckStation validado; secuencia LBA 16/18/22/23/24/25; `A0` firstfile/archivo y `Exec(DIRENTRY)` implementados; traza del init ISO del overlay (root dir) pendiente |
| 2.6 | Recompilar `US.GAM` completo | 2.3 | build reproducible y boot parcial |

## Fase 3 — Runtime y primer hito jugable

| # | Tarea | Depende de | Criterio |
|---|---|---|---|
| 3.1 | CPU R3000A + cop0 + excepciones | 2.6 | tests de instrucciones |
| 3.2 | GTE | 3.1 | vectores GTE del original |
| 3.3 | GPU (VRAM, OT, primitivas) | 3.1 | primer frame del título |
| 3.4 | SPU | 3.1 | voz ADPCM y mezcla |
| 3.5 | CD-ROM/DMA/timers | 3.1 | lectura de WAD desde la copia |
| 3.6 | PSY-Q HLE | 3.1–3.5 | VSync, DrawSync, Pad |
| 3.7 | Boot hasta el título | 3.1–3.6 | sin stubs silenciosos |
| 3.8 | Primera habitación caminable | 3.7 | geometría, texturas, cámara |
| 3.9 | Informe de viabilidad actualizado | 3.8 | riesgos y siguiente hito |

## Fase 4 — Gameplay

| # | Tarea | Depende de | Criterio |
|---|---|---|---|
| 4.1 | Carga de escenarios/WAD | 3.8 | escena completa |
| 4.2 | Actores y animación | 4.1 | comportamiento comparable |
| 4.3 | Colisiones y cámara | 4.2 | trazas diferenciales |
| 4.4 | VM ASL integrada | 4.1 | scripts originales ejecutándose |
| 4.5 | UI/texto/idiomas | 4.1 | fuentes y textos originales |
| 4.6 | Audio/CD-DA/XA | 3.4 | música y voces sincronizadas |
| 4.7 | Guardado | 4.6 | memory card compatible |
| 4.8 | Escenas 1–9 | 4.1–4.7 | recorrido completo |
| 4.9 | Modo fiel validado | 4.8 | golden visual/audio |

## Fase 5 — Modernización

| # | Tarea | Depende de | Criterio |
|---|---|---|---|
| 5.1 | Modo mejorado (resolución/widescreen) | 4.9 | no altera lógica |
| 5.2 | Paquetes de texturas externos | 5.1 | carga y validación |
| 5.3 | Entrada moderna/gamepad | 3.6 | mapeo configurable |
| 5.4 | Guardado moderno | 4.7 | sin romper el original |
| 5.5 | Herramientas de modding | 1.6, 5.2 | documentadas |
| 5.6 | Empaquetado Windows/Linux | 5.1 | reproducible y sin datos |

## Riesgos transversales

| Riesgo | Mitigación |
|---|---|
| Copia incompleta | bloquear extracción completa; pedir copia íntegra |
| Recompilador inmaduro | PoC medible; fallback a intérprete |
| Overlays no detectados | mapa de overlays + hashes |
| PSY-Q mal emulado | contratos y trazas |
| VM ASL incompleta | tests por opcode y comparación |
| Punto fijo/float | prohibido cambiar sin prueba |
| Licencias | ADR-0005 y matriz de licencias |
| Datos del juego en Git | `.gitignore` + revisión CI |
