# Receta de PS1Recomp para HP1

Este directorio contiene el ciclo de recompilación del loader `SLES_036.63` y
del overlay `EURO2.GAM`: el script de build, el post-procesador de nombres, la
lista de funciones y las configuraciones del runtime. Los artefactos
(`recompiled*.cpp`, `build/`, logs, volcados) son locales y no se versionan.

El código de PS1Recomp no se copia aquí: se aplica
[`../patches/ps1recomp/hp1-runtime.patch`](../patches/ps1recomp/README.md)
sobre un clon de <https://github.com/PS1Recomp/ps1-recomp> en
`local/vendor/ps1-recomp`.

## Ciclo

> La lista persistente es `ps1recomp/hp1_recomp4.toml`; el build la usa como
> fallback si no existe `local/ps1recomp/build/hp1_recomp4.toml`. Si la
> regeneras, añade las funciones de bring-up del decodificador STR:
>
> ```bash
> local/vendor/ps1-recomp/build/ps1Analyzer/ps1Analyzer \
>   local/extracted/EURO2.GAM local/ps1recomp/build/hp1_recomp4.toml \
>   --add-func 0x54BC4 --add-func 0x54C54 --add-func 0x30A70 \
>   --add-func 0x30A28 --add-func 0x30A8C
> ```

La primera vez hay que compilar el analizador y el recompilador del clon de
PS1Recomp (el script construye `ps1Runtime` al final, pero no estas dos
herramientas):

```bash
cd local/vendor/ps1-recomp
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release -DPS1RECOMP_BUILD_TESTS=OFF
cmake --build build -j8 --target ps1Analyzer ps1Recomp
cd ../../..
```

```bash
cd hp1-native
export HP1_NO_EARLY_JUMP=1          # no saltar al overlay desde el main del loader
./ps1recomp/build_loader.sh
```

El script necesita el ejecutable `SLES_036.63` extraído de la copia del
usuario (`local/extracted/SLES_036.63`); también acepta la ruta histórica
`local/ps1recomp/SLES_036.63.boot.exe` o la variable `HP1_BOOT_EXE`.

El script añade al TOML del loader una entrada HLE `libgpu_LoadImage` para
`0x00102E44`: el `LoadImage` recompilado usaba un `RECT` en la pila que el
frame de `VSync` pisaba, dejando `w/h = 0x0`. El HLE sube la imagen
directamente a GP0.

## Persistencia

- `local/ps1recomp/build/`: build vivo (configuración, `recompiled*.cpp`,
  logs de CMake/runtime, `vram.ppm`, `pacing.log`).
- `local/artifacts/`: archivo histórico (config, generado, logs, métricas,
  capturas y notas). Ver el
  [`inventario de artefactos`](../docs/session-notes/artifacts-inventory.md).
- **No se usa `/tmp/opencode` para este proyecto.** Los scripts y documentos
  apuntan a rutas dentro de `hp1-native/`.

## Ejecución

Las rutas de los TOML son relativas a `hp1-native/`, así que los comandos se
lanzan desde ahí (el runtime resuelve `cue_path`, `exe_path` y `memcard_dir`
contra su CWD).

Ruta real (sin atajos), con la traza CD:

```bash
cd hp1-native
PS1_BIOS_DEBUG=1 PS1_CD_DEBUG=1 PS1_DISPATCH_PERMISSIVE=1 \
  local/vendor/ps1-recomp/build/ps1Runtime/ps1Runtime \
  --config ps1recomp/hp1_runtime_loader.toml
```

Ruta PoC completa (atajo del loader + tabla de `POTTER.DIR` en el overlay):

```bash
cd hp1-native
HP1_SKIP_CDINIT=1 HP1_PRELOAD_OVERLAY_DIR=1 \
PS1_CD_DEBUG=1 PS1_BIOS_DEBUG=1 PS1_DISPATCH_PERMISSIVE=1 \
  local/vendor/ps1-recomp/build/ps1Runtime/ps1Runtime \
  --config ps1recomp/hp1_runtime_loader.toml
```

Título y menú (texturas + pad):

```bash
cd hp1-native
HP1_SKIP_CDINIT=1 HP1_PRELOAD_OVERLAY_DIR=1 HP1_FORCE_AUDIO_CONSUME=1 \
HP1_RING_FILL=1 HP1_MOVIE_ZERO_LBA=241521 HP1_TICK_TIMER=1 HP1_PAD_BRIDGE=1 \
PS1_INPUT_SCRIPT="800:start,1400:cross" PS1_DISPATCH_PERMISSIVE=1 \
  local/vendor/ps1-recomp/build/ps1Runtime/ps1Runtime \
  --config ps1recomp/hp1_runtime_loader.toml
```

## Variables de entorno

| Variable | Efecto |
|---|---|
| `PS1_CD_PUMP_BUDGET` | Sectores despachados por `drainPendingCallbacks`. Por defecto **1** (ritmo de interrupción real). Subirlo acelera juegos que solo consumen en el callback, pero desborda anillos que consumen desde el código principal. |
| `PS1_CD_TICKS_PER_FRAME` | Tick del controlador CD por VBlank (por defecto 1). Con 4 y `PS1_CD_PUMP_BUDGET=4` la carga del nivel va ~4× más rápida sin cambiar el pacing del juego. |
| `PS1_TURBO` | Ejecuta el pump de VBlank/CPU a **N×** tiempo real (por defecto 1). Útil para atravesar pantallas de carga; valores altos (8) desincronizan el render y pueden corromper la carga. |
| `HP1_CARD_POLL` | Diagnóstico: entrega `SwCARD`/`HwCARD` (`EvSpINT`) cada 45 VBlanks para comprobar si el juego espera la tarjeta. No cambia la carga. |
| `PS1_CD_CONTINUOUS` | Avanza el CD desde los puntos de yield del juego (no solo por VBlank). El *pump* normal ya alimenta el streaming de libcd; este flag añade un tick extra cada 64 yields y solo hace falta para cargas que no consumen anillo. |
| `HP1_MEMBER_GUARD` | Diagnóstico: detiene el CD al llegar al final del último miembro abierto (`hp1_note_open`). El loader lee un bloque contiguo que cruza miembros, así que **atasca** la carga; desactivado por defecto. |
| `PS1_CD_AUTOACK` | Diagnóstico: auto-ack del sector al consumir el anillo. Solo útil si se respeta la longitud del stream. |
| `HP1_OVERLAY_READ_HLE` | **Por defecto activo** en el build actual: sirve el lector `0x10CDC` desde `POTTER.DAT` (`hp1_note_open` + `hp1_overlay_read_fast`), sin CD ni anillo. Evita la corrupción del XSPD de WADs grandes a partir de ~`0x50000`. Opt-out: `HP1_NO_OVERLAY_READ_HLE=1` para volver al lector real. |
| `HP1_TRACE_OVERLAYREAD` | Traza cada lectura servida por el HLE (`[OVREAD-IN]`, antes de copiar). Un tamaño mayor de 16 MiB se recorta con aviso. |
| `HP1_TRACE_FILL` | Traza el relleno del anillo del overlay: cada 64 sectores y cada 1024 descartes por backpressure. |
| `HP1_TRACE_STATE` | Cada 60 frames: estado principal (`0x7759C`), estado guardado y transición (`0x78E90`/`0x78E8C`). |
| `HP1_TRACE_DISPLAY` | Cada cambio de área de display (`GP1 0x05`). Las capturas deben recortarse en `(0,0)` o `(0,256)`. |
| `HP1_TRACE_CHUNK` | Cabeceras de bloque del WAD (`magic`, `size`, `fin`) que lee `0x17754`. |
| `HP1_STATE_GUARD` | Workaround: conserva el último estado principal válido (0-14) en `0x7759C` si el pool de primitivas lo machaca. |
| `HP1_FORCE_TRANSITION` | Diagnóstico: aplica una vez `0x7759C = 0x775A4` cuando el estado 6 tiene el efecto terminado pero el callback ya borrado. Con un número (`HP1_FORCE_TRANSITION=9000`) espera a ese frame. Sirve para verificar la ruta de carga del nivel; fuerza también fundidos que no deben cambiar de estado. |
| `HP1_TRANSITION_LATCH` | Diagnóstico: aplica `0x7759C = 0x775A4` cuando el callback de efecto pasa de vivo a cero con `done=1`, sólo tras N frames en estado 6 (por defecto 600). No disparó: el callback nunca se ejecuta (ver `GOAL.md`). |
| `HP1_TRACE_EFFECT` | Traza cada 60 frames el estado del efecto de transición: callback `0x78984`, `done` `0x78188`, progreso `0x7818C`, paso `0x78190`, id de pantalla y flag de tarjeta. |
| `HP1_WATCH_STATE` | Watchpoint de escritura en `0x7759C` con backtrace host si el valor no es un estado válido. |
| `HP1_NO_SKIP_CARD` | Desactiva la interceptación del aviso de tarjeta (watchpoint `0x7759C`: 6 → 3 con destino 4 y descriptor de partida nueva `0x823D9 = 01 01 00 07`, `T1L1M007`, `[NEW-GAME-DESC]`). |
| `HP1_NO_HOLD_STATE4` | Desactiva la limpieza del efecto de entrada en estado 4; sin ella, su finalización devuelve al menú. |
| `HP1_SKIP_CARD_NEXT` | Diagnóstico: fuerza el estado destino del skip del aviso (por defecto 4 cuando el estado guardado es 3). |
| `HP1_NEW_GAME_DESC` | Diagnóstico: fuerza el descriptor `0x823D9 = 01 01 00 07` (`T1L1M007`, Hogwarts) al saltar el aviso. Carga el WAD, pero el estado 3 se queda en la pantalla de carga (ver `docs/session-notes/2026-12-02-handoff.md`). |
| `HP1_LEVEL_DIRECT` | Diagnóstico: fuerza 3 → 4 a los 60 frames (o `HP1_LEVEL_DIRECT_AT=N`); interrumpe la carga real y deja la pantalla de carga. |
| `PS1_WATCH_RANGE_LO/HI` | (runtime) Vigila un rango físico de RAM e imprime valor + backtrace en cada escritura. |
| `PS1_EVENT_TRACE=<id>` | Traza consultas/aciertos de `testEvent`/`waitEvent` para el descriptor indicado. |
| `PS1_CD_PVD_SHIM` | Restaura el PVD sobre la lectura del path table (experimento del loader). Desactivado por defecto. |
| `HP1_SKIP_CDINIT` | Salta `FUN_00100470` e inyecta la tabla/`CdlFILE` del loader. |
| `HP1_SKIP_LOADING` | Salta la pantalla de carga `FUN_00100F78`. |
| `HP1_PRELOAD_OVERLAY_DIR` | Inyecta la tabla de `POTTER.DIR` en los globals del overlay al entrar en su `open` de miembro. |
| `HP1_TRACE_READER` | Traza el lector del anillo (`FUN_001007e0` / `FUN_00010cdc`). |
| `HP1_TRACE_OPEN` | Traza el `open` de miembro del overlay y el índice en la tabla. |
| `HP1_TRACE_SPU` | Traza el estado del secuenciador de audio (`pending`/`cur`/`last`). |
| `HP1_SKIP_SPU_WAIT` | Experimento: fuerza "listo" cuando `pending == 0` en el secuenciador. |
| `PS1_WATCH_WRITE=<addr>` | Informa de cada escritura a esa dirección con backtrace del host. |
| `PS1_SPU_DEBUG` | Traza IRQ/keyOn/mezclador del SPU. |
| `HP1_FORCE_AUDIO_CONSUME` | Workaround: trata `pending` como 1 cuando hay bloques en el secuenciador. |
| `HP1_TRACE_VS` | Traza el callback de VSync (swap). |
| `HP1_TRACE_VSYNC_CB` | Traza las llamadas a `VSyncCallback` (función, previa y `ra`). |
| `HP1_TRACE_PAD` | Traza `PadInit`/`PadInitDirect`/`PadRead` y el valor devuelto. |
| `HP1_TRACE_ENGINE` | Traza el frame del motor `FUN_00035CD4` (listas, render, fade). |
| `HP1_TRACE_DRAWOT` | Traza las llamadas a `DrawOTag` (puntero OT y `ra` del llamante). |
| `HP1_TRACE_HOOKENTRY` | Traza `HookEntryInt` (struct `EXEC`) y su llamante. |
| `HP1_TRACE_INPUT` | Traza el estado/edges del pad en `FUN_00013A20`. |
| `HP1_TRACE_PAD_BRIDGE` | Traza el puente de pad (`raw`/`pressed`/readback/`conn`). |
| `HP1_TRACE_DISPMASK` | Traza `SetDispMask` con su argumento y `ra`. |
| `HP1_TRACE_E1` | Traza los draw modes `0xE1` y su página de textura. |
| `HP1_TRACE_LOADIMAGE` | Traza el `LoadImage` HLE: rect, fuente y primeras palabras. |
| `HP1_DEBUG_SCREEN_FILL` | Diagnóstico: pinta un rect 64×64 antes del snapshot para validar display/rasterizado. |
| `HP1_MOVIE_ZERO_LBA`, `HP1_MOVIE_ZERO_SECTORS` | Workaround: sirve sectores a cero en la ventana LBA de la intro (`EA.STR` en 241521, 761 sectores) para que el reproductor STR llegue al final. |
| `HP1_TICK_TIMER` | Workaround: encola `FUN_00042560` una vez por VBlank para avanzar el timer `0x78A9C`. |
| `HP1_PAD_BRIDGE` | Workaround: escribe los botones activo-alto en el struct del puerto (`0x78CDC+6`/`0x78D10+6`); el driver del juego genera `~botones` en `0x78D48` para `FUN_00013A20`. |
| `HP1_TRACE_VM2` | Traza los primeros 300 opcodes de la VM con `pc`, `op` y `arg`. |
| `HP1_TRACE_VMJMP` | Traza los saltos atrás de la VM (bucle del script). |
| `PS1_STALL_SAMPLE=<ms>` | Muestrea el hilo del juego y vuelca el backtrace cuando se atasca. |
| `PS1_CD_FORCE_POTTER_DIR`, `PS1_CD_SKIP_PT`, `HP1_FORCE_OVERLAY_LBA` | Experimentos locales; no forman parte de la ruta final. |

## Estado

- El loader real completa `LEGAL.IMG` (LBA 945→1065) y `Exec(DIRENTRY)` salta
  al overlay en `0x5B274`.
- El overlay inicializa heap/eventos/CD/pad, dibuja listas GPU y lee miembros
  de `POTTER.DAT` (con `HP1_PRELOAD_OVERLAY_DIR=1`).
- La VM ya no pierde la tabla de handlers: `detectOverlayJumpTable` recupera
  las tablas de salto de los overlays (176 entradas en `FUN_0003C8F4` en vez
  de 37). El script recorre sus 8 casos por frame y `FUN_00035CD4` corre
  1200+ veces en 15 s; el modo estricto ya no aborta.
- El decodificador STR/MDEC necesitó añadir a mano `0x54BC4`, `0x54C54`,
  `0x30A70`, `0x30A28` y `0x30A8C`; con ellos la intro deja de bloquear.
- La ruta de render está validada. Con `HP1_MOVIE_ZERO_LBA=241521`,
  `HP1_TICK_TIMER` y `HP1_PAD_BRIDGE` la intro termina, el timer `0x78A9C`
  avanza y la transición cambia las entidades de `0xD5168` a
  `0xDC1E8/0xDC07C`; la OT en `call#500` tiene 238 `0x3C` + 76 `0x64` +
  6 `0x34`.
- Texturas: el uploader del overlay (`0x5A2B0`) recortaba contra
  `info.w/h` (0x6FB56/0x6FB58/0x6FB5A) y `ResetGraph` hleado los dejaba a 0.
  Con `[timing] gpu_info_addr = "0x6FB56"` (1024×512) se emiten **449
  `GP0 0xA0`** y el título se dibuja completo (logo, nubes, menú).
- Pad: las tablas A0/B0/C0 se movieron a ROM BIOS (`0x1FC40000`) porque la
  pila del juego (`0x801FFFF0`) las borraba. `PadGetState`/`PadState`
  (`0x5D3CC`/`0x5D2CC`) se resuelven por HLE (7) y `HP1_PAD_BRIDGE=1`
  inyecta los botones en `0x78CDC+6`; el mensaje "Controlador no
  encontrado..." desaparece y el menú responde.
- VSync: el wrapper del juego espera el bit 31 de GPUSTAT (campo); se
  alterna por VBlank. El contador `[0x70A38]` lo actualiza `0x62C58`, que se
  registra vía la `InterruptCallback` estática (`0x58894`): el runtime
  refleja `[0x6EA60]` en `psyq_state().intrCallback[0]`.
- El bucle de espera `0x5B714` se amplía de `<< 15` a `<< 20` en el
  post-proceso para que quepan varios VBlanks (workaround de timing).
- Memory card: se entrega también el evento **`F0000009` (SwCARD)**, que es
  el que el juego espera en `waitEvent`.
- Resultado actual (2026-12-02): título → idioma → menú → «Empezar partida» →
  carga de `T1L1M007.WAD` y pantalla de carga 3D del castillo. La escena
  jugable del hall **todavía no se alcanza**: el frame handler del estado 3
  no vuelve y el fundido se queda en `progress=0xEF`. Detalle y siguientes
  pasos en [`../docs/session-notes/2026-12-02-handoff.md`](../docs/session-notes/2026-12-02-handoff.md).

## Inspección de frames (Godot)

`../hp1-godot/tools/vram_report.gd` analiza los PPM de `PS1_VRAM_DUMP_PATH` /
`PS1_SHOT_EVERY` (nonblack, luma, diff por página de display) de forma
determinista y sin dependencias externas:

```sh
godot --headless --path ../hp1-godot -s tools/vram_report.gd -- <dir-o-ppm>
```

Detalle del enfoque en [`../../hp1-godot/README.md`](../../hp1-godot/README.md) y en
[`../docs/architecture/ps1recomp-poc.md`](../docs/architecture/ps1recomp-poc.md).

## Memory card (decisión 2026-11-22)

Por defecto el runtime arranca **sin tarjeta** (`setPresent(false)` en ambos
puertos): con tarjeta presente, el chequeo de «Comprobando TARJETA DE
MEMORIA» bloquea el bucle principal del juego en el estado 6 y el efecto de
transición no termina.

- `PS1_CARD=1` reactiva el HLE de tarjeta (para depurarlo). El salto
  automático del aviso «sin tarjeta» sigue activo; para ver el aviso real,
  añade `HP1_NO_SKIP_CARD=1`.
- El guardado del port será un sistema de PC (formato propio sobre el bloque
  de estado `0x82404` + tupla de localización), no la tarjeta PS1.
  Detalle en `GOAL.md`.
