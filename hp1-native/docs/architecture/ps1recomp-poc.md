# PoC PS1Recomp sobre `EURO2.GAM`

- **Fecha:** 2026-11-15.
- **Objetivo:** comprobar si PS1Recomp puede analizar, recompilar y ejecutar el
  ejecutable principal de SLES-03663 sin emulador MIPS.
- **Resultado:** análisis y recompilación correctos; runtime compilado y en
  **bring-up** (título, idioma, menú y prólogo visibles; escena 3D pendiente).
- **Persistencia:** build vivo en `local/ps1recomp/build/`; archivo histórico
  en `local/artifacts/` (config, generado, logs, métricas, capturas y notas).
  Ver el [`inventario de artefactos`](../session-notes/artifacts-inventory.md).
  No se usa `/tmp/opencode` para este proyecto.

## Versiones

| Herramienta | Versión |
|---|---|
| PS1Recomp | commit `49c4a51` (2026-11-14) |
| CMake | 4.5.0 |
| GCC | 16.2.1 |
| SDL2 | `sdl2-compat` 2.32.74 |
| Ghidra (mapa aparte) | 12.2 + `ghidra_psx_ldr` 2026.11.08 |

## Procedimiento

```bash
# 1. Dependencias locales (ignoradas por Git)
git clone https://github.com/PS1Recomp/ps1-recomp local/vendor/ps1-recomp
cd local/vendor/ps1-recomp
git checkout 49c4a51
git submodule update --init --recursive
git apply ../../../patches/ps1recomp/hp1-runtime.patch
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release -DPS1RECOMP_BUILD_TESTS=OFF
cmake --build build -j8 --target ps1Analyzer ps1Recomp
cd ../../..

# 2. Generar el C++, compilar el runtime y ejecutar el PoC
./ps1recomp/build_loader.sh

# 3. Ejecutar manualmente (desde hp1-native)
local/vendor/ps1-recomp/build/ps1Runtime/ps1Runtime \
  --config ps1recomp/hp1_runtime_loader.toml
```

`ps1recomp/` contiene la receta versionada (script, post-proceso, lista de
funciones y TOML del runtime). Los artefactos —config generada, C++ y logs—
viven en `local/ps1recomp/build/`, ignorados por Git. El C++ generado es un
derivado del juego y no se versiona.

## Resultados del análisis

| Métrica | Valor |
|---|---:|
| Funciones detectadas | 1.556 |
| Funciones de juego | 1.453 |
| Funciones PSY-Q | 103 |
| Stubs | 25 |
| Passthroughs | 8 |
| Funciones recompiladas | 1.515 |
| Tamaño del C++ generado | 5,8 MB |
| Tiempo de recompilación | 0,07 s |
| Entrada | `0x0005B274` |

El runtime compila y enlaza con el C++ generado y arranca la ejecución en
`0x0005B274`.

## Bring-up

El runtime aborta por defecto cuando el código recompilado llama a una
dirección que el recompilador no emitió. Con `PS1_DISPATCH_PERMISSIVE=1`
registra `Unknown target` y continúa, lo que permite inventariar los huecos.

Cadena observada:

| Iteración | Call no emitido | Sitio de llamada | Acción |
|---|---|---|---|
| 1 | `0x5BE74` (interno de `sprintf`) | `0x5BA68` | `--add-func 0x5BE74` |
| 2 | `0x5B814` | `0x663FC` | `--add-func 0x5B814` |
| 3 | `0x5BFF8` | `0x584B8` | `--add-func 0x5BFF8` |

Las tres direcciones están en el rango PSY-Q y existen en el mapa de Ghidra
pero no en el config inicial del analizador. Es un problema de **detección de
funciones del SDK**, no de traducción: el código emitido para las funciones
detectadas es válido y se ejecuta.

## Ruta correcta: loader + overlay

El arranque directo de `EURO2.GAM` ejecuta código recompilado, pero deja la
VRAM en negro: el cargador `SLES_036.63` es quien inicializa pila, heap, CD y
carga el ejecutable principal en `0x80010000`.

`ps1Analyzer --scan-overlays` sobre el BIN detecta:

```
EURO2.GAM -> RAM 0x00010000, 430080 bytes, 810 funcs, MIPS 94% [PS-X EXE]
```

Se generó un config combinado:

- `[binary]` = `SLES_036.63.boot.exe` (loader, entry `0x00103DE8`);
- `[[overlays]]` = `EURO2` con `binary_path` al `EURO2.GAM` extraído,
  `ram_base = 0x10000`, `size = 0x69000`.

**Intento A** con las 1.518 funciones del config del analizador principal:
`ps1Recomp` genera 1.754 entradas de dispatch, pero el C++ **no compila**.
El recompilador de overlays calcula el tamaño de cada función por distancia a
la siguiente y algunas direcciones del config son datos, no código; aparecen
llamadas a `func_0FE8...`, `func_0FFC...`, etc. No es un fallo del emisor MIPS,
sino de los límites de función usados para el overlay.

**Intento B** con las 811 funciones de `--scan-overlays`: el C++ compila
parcialmente, pero el emisor de overlays sigue usando `func_<addr>` para
llamadas internas y no aplica los `[[hle_functions]]`; quedan cientos de
símbolos sin definir.

**Intento C (final de esta sesión):**

- Se parcheó localmente `ps1Recomp` para aceptar un array `sizes` y usar los
  tamaños del config del analizador (evita interpretar datos como código).
- Se añadieron envoltorios `func_<addr>` → `overlay_EURO2__<addr>` y stubs
  visibles (`recomp_dispatch`) para las llamadas PSY-Q que el camino de
  overlays no HLEa.
- Config combinado: loader `SLES_036.63` (208 funciones) + overlay `EURO2`
  (1.518 funciones); 1.755 entradas de dispatch; C++ de 6,5 MB.
- El runtime **compila y ejecuta** el loader.

Resultado de ejecución (20 s, `PS1_DISPATCH_PERMISSIVE=1`):

```
[GPU] FillRect ... / GP1(0x05) display area / DMA LL / LinkedList
[DISPATCH] Unknown target: 0x00104258 (loader callback)
[CD timeout: CD_cw:(CdlNop) Sync=NoIntr, Ready=NoIntr]
[CD timeout: CD_cw:(CdlReset) Sync=NoIntr, Ready=NoIntr]
[CD timeout: CD_cw:(CdlSetmode) Sync=NoIntr, Ready=NoIntr]
[clocks] 1136 frames (56.9/s), guest vblank 1135
[VRAM-DUMP] 0 non-zero pixels
```

El `CD timeout` inicial se resolvió unificando toda la libcd en HLE. El loader
ejecuta init de GPU y CD, pero su `main` (`func_0010014C`) no retorna: queda
en el bucle de ficheros/CD. Con el workaround local (precargar `EURO2.GAM` y
saltar al overlay al entrar en `main`) se alcanza la entrada `0x5B274`, pero el
overlay arranca su propio driver con un anillo sin inicializar. La ruta
correcta es dejar que el **loader real** cargue el overlay.

El intento directo de `EURO2.GAM` (sin loader) también compila y ejecuta, pero
la VRAM queda negra: sin el loader no se inicializan pila, heap y CD.

### Diagnóstico del CD y unificación libcd

La primera ejecución del loader mostraba `CD timeout` en `CdlNop`,
`CdlReset` y `CdlSetmode`. La causa era una **mezcla de HLE y código nativo**
dentro de la misma libcd:

- `libcd_CdControl`, `libcd_CdInit` iban por HLE (estado `psyq_state`);
- `libcd_CD_cw` y `libcd_CD_sync` se recompilaban y leían/escribían los
  globals nativos del loader (`0x10C96C`, etc.);
- el HLE no actualizaba esos globals y el nativo no veía el estado HLE.

Se unificó toda la libcd en HLE (salvo las funciones puras `_cmp`,
`CdPosToInt`, `CdIntToPos`) y se añadieron alias en el runtime:

```
libcd_CD_cw        -> hle_libcd_CdControl
libcd_CD_sync      -> hle_libcd_CdSync
libcd_CD_getsector -> hle_libcd_CdGetSector
libcd_CdControlB   -> hle_libcd_CdControl
libcd_CD_init      -> hle_libcd_CdInit
libcd_CD_ready     -> hle_libcd_CdReady
libcd_CD_flush     -> stub (1)
libcd_CD_initvol   -> stub (1)
```

Resultado: **los `CD timeout` desaparecen**. El loader ejecuta init de GPU y
avanza hasta su lector de ficheros con anillo. Ver la sección siguiente.

### Loader real y anillo CD (2026-11-15)

Con `HP1_NO_EARLY_JUMP=1`, el loader real ejecuta:

- `func_00100470`: `CdInit`, `InitHeap`, inicialización del file system y
  registro del callback del anillo.
- `func_001007E0`: lector con **anillo de 16 buffers de 2048 bytes**. La tabla
  de punteros está en `GP+0x70` (en la práctica `0x10D654`; buffers en
  `0x1F0000`, `0x1F0800`, …).
- Secuencia real observada en DuckStation: LBA 16 (PVD), 18 (path table),
  **22 (root dir)**, 23 (`SYSTEM.CNF`), 24 (`SLES_036.63`), 25+ (stream del
  fichero). La copia PAL tiene el root dir en **LBA 22**, no en 18.
- `CD_newmedia`/`func_00104F38` lee el PVD y el path table en el **mismo**
  buffer `0x114DB0` y comprueba `"CD001"` en `0x114DB1`; el path table pisa el
  PVD y la comprobación falla. Un shim local cachea/restaura el PVD.
- La tabla de ficheros del loader (`GP+724`/`GP+744`) queda a cero tras el
  parser; un workaround local precarga las 202 entradas de `POTTER.DIR` en
  `0x1F8000` y apunta `GP+724`/`744` a ellas.
- La lectura de 4 bytes del driver sigue empezando en LBA 18; con
  `PS1_CD_FORCE_POTTER_DIR=1` se fuerza a LBA 263 (cabecera de `POTTER.DIR`),
  pero el loader aún no salta al overlay.

Correcciones necesarias en el runtime:

- `CD_init`/`CD_initvol` **internos** devuelven 0 en éxito; el `CdInit`
  público devuelve 1. Mezclar ambas convenciones hacía que el wrapper nativo
  imprimiera `CdInit: Init failed`.
- `drainPendingCallbacks` debe comprobar `cdIntPending_` y aceptar la pila alta
  de HP1 (`0x807FFE10` → `0x1FFE10` con la máscara de 2 MB).
- `CdControlB(0x06)` del driver nativo: destino = tabla del anillo; el primer
  `ReadN` usa el `Setloc` y los siguientes continúan desde `currentLba_`.
- `CdReadCallback` (INT1), `CdReadyCallback` (INT4) y `CdDataCallback` son
  slots distintos; fusionarlos perdía el callback del anillo.
- `PS1_CD_FORCE_POTTER_DIR=1` y `PS1_CD_SKIP_PT=1` son experimentos locales;
  no forman parte de la ruta final.

Estado: el loader consume el anillo y completa la carga de `LEGAL.IMG`
(120 sectores, LBA 945→1065); `Load("EURO2.GAM")` y `Exec(DIRENTRY)` saltan al
overlay en `0x5B274`. El overlay inicializa heap/eventos/CD/pad y dibuja listas
GPU, pero su init ISO no lee el root dir y su tabla de miembros queda vacía;
con el workaround `HP1_PRELOAD_OVERLAY_DIR=1` abre `REFLECT.DAT` y lee miembros
de `POTTER.DAT`. **Sin frame visible todavía** (VRAM a 0 píxeles no negros).

### File system del loader (decompilado)

La decompilación de Ghidra aclara las funciones clave:

- `FUN_00100470`:
  - `CdSearchFile(&DAT_0010d858, "\\POTTER.DIR;1")`;
  - `DAT_0010d8a0 = CdPosToInt(&DAT_0010d858)` (LBA 263);
  - `FUN_001007e0(&DAT_0010d8cc, 4)` lee el **count** de `POTTER.DIR`;
  - `DAT_0010d8b8 = malloc(count * 20)` y `FUN_001007e0(table, count*20)`
    lee la tabla;
  - `CdSearchFile(&DAT_0010d878, "\\POTTER.DAT;1")` (LBA 265).
- `FUN_001005c4` (open de miembro):
  - `strrchr(path, '\\')`; si devuelve NULL usa el path original;
  - busca el nombre de 12 bytes en `DAT_0010d8b8`/`0x10D8CC`;
  - el campo `+12` es el **offset** y `+16` el **size** (al revés que
    `POTTER.DIR`, que guarda size/offset); el workaround intercambia ambos.
- `A0(0x1F)` es **`strrchr`**, no `open`; el open real es `B0(0x32)`.
  `A0(0x42/0x43)` son `firstfile`/`nextfile` ISO9660: se implementaron con
  `VirtualFs::findFile` (antes se redirigían a la búsqueda de memory card).
- `VirtualFs::readArchiveMember` lee miembros de `POTTER.DIR`/`POTTER.DAT`
  directamente del disco (sin cargar los 494 MB de `POTTER.DAT`).

### Causa raíz del bloqueo del anillo (resuelta)

`Bios::drainPendingCallbacksSlow` despachaba hasta **32 sectores** por llamada
(`MAX_SECTORS_PER_DRAIN`). El anillo del loader tiene **16 buffers**: la ráfaga
llenaba el anillo y lo desbordaba antes de que `FUN_001007e0` pudiera consumir
un solo sector. En hardware cada INT1 es una interrupción y el código principal
corre entre sector y sector.

Corrección: `PS1_CD_PUMP_BUDGET` (por defecto **1 sector por drain**). Con eso
`FUN_001007e0` consume, `d8b4`/`d8c8` avanzan y la lectura termina:

```
[READER] enter size=245760 d898=0 d8a0=945 d8b4=0 d8c8=0 d8c4=1
[READER] start ... d8c4=0
[READER] exit  rem=0 d8a0=1065 d8b4=14 d8c8=14
```

`FUN_001007e0` verificado: `d898` = bytes restantes del sector, `d89c` = 0x800,
`d8a0` = LBA actual, `d8b4` = índice consumidor, `d8c8` = índice productor,
`d8c4` = flag de arranque/reinicio (0 = leyendo, 1 = reiniciar, 4 = fin).

### Exec del overlay (resuelto)

- El stub de `Exec` de libapi salta a la tabla A0 con índice **`0x43`**, no
  `0x71` como asumía el runtime.
- El argumento **no es un nombre**: es el `DIRENTRY` que devolvió
  `A0(0x42)` (`firstfile`); contiene `name[20]`, `attr`, `size` y `start`
  como `CdlLOC` BCD.
- `A0(0x43)` ahora: lee el `DIRENTRY`, localiza el fichero (ISO o archivo),
  valida `PS-X EXE`, copia los segmentos (aceptando direcciones **físicas**
  como `0x00010000`, no solo KSEG0), fija `pc0`/`gp`/`sp` y despacha a
  `0x0005B274` (`EURO2.GAM`, `t_addr=0x10000`, `t_size=0x69000`).

### CD_getsector y shim del PVD

- `CD_getsector` del BIOS no copia por software: programa **DMA canal 3** desde
  el CDROM. El HLE devolvía 0 sin transferir, así que el `data_ready_callback`
  de libcd nunca llenaba el anillo. Ahora copia el sector listo con
  `takeSectorPayload`.
- El shim que restauraba el PVD sobre el path table queda **desactivado por
  defecto** (`PS1_CD_PVD_SHIM=1` para el experimento del loader): el overlay
  lee PVD y path table en el mismo buffer y el shim le machacaba los datos.

### Estado del overlay

- La ruta real (sin atajos) llega a `Now Execute.....` y salta a
  `overlay entry 0x5B274`; imprime `Loaded Failed` porque el `Load` del loader
  no marca el flag, pero `Exec` se ejecuta igual.
- El overlay inicializa heap, eventos, CD y pad; su init ISO lee PVD (LBA 16)
  y path table (18) pero **no el root dir**, así que su tabla de miembros queda
  vacía y `open("REFLECT.DAT")` falla.
- Workaround PoC `HP1_PRELOAD_OVERLAY_DIR=1`: inyecta la tabla de
  `POTTER.DIR` en `DAT_00078b28`/`DAT_00078b3c` y el `CdlFILE` de
  `POTTER.DAT` en `DAT_00078ae8` al entrar en `overlay_EURO2__00010AF8`
  (después del clear de BSS del overlay). Con eso `REFLECT.DAT` se abre y el
  juego lee miembros de `POTTER.DAT` (LBA 5305+) y emite listas GPU.
- Combinación reproducida: `HP1_SKIP_CDINIT=1 HP1_PRELOAD_OVERLAY_DIR=1`
  (atajo + workaround). Sin `HP1_SKIP_CDINIT`, el loader real también salta al
  overlay, pero sin tabla inyectada.
- **Aún no hay frame visible**: la VRAM sigue a 0 píxeles no negros.

### Siguiente bloqueo: secuenciador de audio

Con la tabla inyectada el overlay abre `REFLECT.DAT` y `FESOUND.WAD`, pero se
queda en el bucle de audio de `FUN_0004A744`:

```c
do { iVar2 = FUN_00046de4(DAT_00078750); } while (iVar2 == 0);
```

`FUN_00046de4` llama a `FUN_00046d0c` (consumidor de la cola de bloques SPU) y
devuelve `cur == last`. Trazado con `HP1_TRACE_SPU`:

```
[SPU] ctx=0x0008BFDC pending=0 cur=0x0008D01C last=0x0008D038
```

`pending` (`+0x34`) es 0, así que el consumidor no avanza `cur` (`+0x38`) y el
bucle espera indefinidamente (22,7 M de iteraciones medidas). El experimento
`HP1_SKIP_SPU_WAIT=1` fuerza "listo" cuando `pending == 0`: el juego sale del
bucle pero tropieza con otro fallo (`Couldn't open file: ".WAD"`) y sigue sin
dibujar geometría. El secuenciador de audio queda como el siguiente frente.

Detalle medido con `PS1_WATCH_WRITE` y `PS1_SPU_DEBUG`:

- `+0x34` solo se inicializa a 0 (`FUN_00047A90`, `FUN_0004A5D4`); ninguna otra
  escritura lo toca, así que el consumidor nunca avanza.
- El juego configura la IRQ del SPU (`irqAddr=0x2242` → byte `0x11210`) y deja
  `spuCtrl=0xC0A0` (bit 6 = IRQ enable).
- Las 72 llamadas a `SpuSetKey` encienden las 24 voces con `start=0x200`
  (byte `0x1000`), `pitch=0x3FFF` y `repeatAddr=0x200`: la voz reproduce un
  **loop al inicio** y nunca alcanza `0x11210`, por lo que `IRQ fired` es 0.
- El mezclador sí corre (26 callbacks de audio en 25 s) con `v0.addr=0x1000`
  fijo y `adsrPhase=2`, `adsrVolume=32767`.

Es decir: falta que la transferencia/IRQ del SPU cierre el ciclo que incrementa
`pending`. Es el siguiente frente, no un problema del recompilador.

### Dos deadlocks del vblank (corregidos)

1. **Yield ausente en el bucle de espera del audio.** El generador no inserta
   `drainPendingCallbacks()` en `L_0004A8C8` (`FUN_0004A744`), el
   `do { FUN_00046de4 } while (!listo)`. Sin yield, el reloj de vblank se
   congela (`vsyncCounter` se quedó en 185) y nada avanza. El post-proceso
   inyecta el drain en ese bucle (`fix_overlay_names.py`).
2. **Trabajo de vblank solo desde `hle_VSync`.** `Bios::triggerVBlankEvent`
   --que encola el callback de swap (`gpuSwapCb`) del juego-- solo se llamaba
   al final de `hle_VSync`. Un juego que espera en un bucle nunca lo invoca.
   Ahora `drainPendingCallbacksSlow` consume `vblankPending` y ejecuta el
   trabajo de vblank una vez por frame, como la interrupción real.

Efecto medido: el juego pasa de **186 a ~650 frames** y el `VSyncCallback`
(`0x53E64`) se ejecuta cada frame. El secuenciador sigue esperando a que
`DAT_00079148` supere 3 para entrar en su tick (`FUN_00053DE0` →
`FUN_00053D14`), así que el audio aún no arranca.

Detalle del flag, medido con `PS1_WATCH_WRITE=0x79148`: **solo se inicializa a
0** (BSS del overlay). El propio callback `0x53E64` lo incrementaría hasta 100
si fuese distinto de 0, pero nadie lo activa. El siguiente frente es encontrar
quién debe ponerlo a 1 (o qué fase del juego lo hace antes del audio).

### El nombre base de los `.WAD` (`0x7911C`)

Con `HP1_FORCE_AUDIO_CONSUME=1` (workaround que trata `pending` como 1 cuando
hay bloques) el juego sale del bucle y recorre las cargas:

```
[OPEN] RA=0x00011814 'REFLECT.DAT'    -> idx=65
[OPEN] RA=0x0004D71C 'FESOUND.WAD'    -> idx=8
[OPEN] RA=0x000194F0 'ENGLISH.BIN'    -> idx=7
[OPEN] RA=0x0004D71C 'FETHUND.WAD'    -> idx=9
[OPEN] RA=0x00017A10 '.WAD'           -> idx=-1   (halt)
```

`FUN_00017754` (motor) construye el nombre con
`strcpy(buf, 0x7911C)` + `strcat(buf, ".WAD")`. `0x7911C` es
`gp+0x1B80`, está en BSS y **solo se usa como fuente**: ninguna instrucción lo
escribe (ni gp-relativa ni por referencia directa). Resultado: `".WAD"` y el
`while(1)` de error del `open`.

Es el siguiente bloqueo concreto: falta la inicialización del nombre base
(probablemente ligada a la selección de idioma/perfil).

Solo existen dos `.WAD` en el binario PAL (`FETHUND.WAD` en `0x775C8` y
`FESOUND.WAD` en `0x775D4`, elegidos por `DAT_0007759C`).

El tercero **no** es un nombre fijo: `FUN_00017754` lo construye con
`sprintf(0x7911C, fmt, ...)` y los formatos de `0x77940..0x77970`:

| tipo | formato | prefijo | ficheros en `POTTER.DIR` |
|---|---|---|---|
| 0 | `T%1dL%1dM%03d` | `T1L*` | 59 |
| 1 | (sin rama) | — | 0 |
| 2 | `T%1dS%1dM%03d` | `T1S*` | 0 |
| 3 | `T%1dI%1dM%03d` | `T0I*`/`T1I*` | 5 |

El llamador `FUN_000264F8` pasa `DAT_000823D8[3]` como tipo:

```c
DAT_00078a98 = FUN_00017754(DAT_000823d8[1], DAT_000823d8[2],
                            DAT_000823dc, DAT_000823d8[3]);
```

Con el tipo a **1** el `switch` no tiene rama: salta al `default` (0x17938) al
`strcpy` sin ejecutar el `sprintf`, el buffer queda vacio y sale `".WAD"`.
Medido con `HP1_TRACE_WAD`: `type(t3)=1 base=''`.

Es decir, el bloqueo depende del **estado del juego** (`DAT_000823D8[3]`), no
del runtime. Siguiente paso: determinar de donde se carga esa estructura y si
el valor 1 es correcto para la pantalla en la que estamos.

### El `sprintf` (corregido)

El nombre no salia porque el `sprintf` **no formateaba**:

- El recompilador parte `sprintf` en varios bloques y emite
  `recomp_dispatch(rdram, ctx, 0x5B814)` para el bucle interno. Esa direccion
  no estaba en `recomp_func_table`, asi que el dispatch no hacia nada y la
  funcion terminaba sin escribir. Se registro `0x5B814` como funcion en
  `build_loader.sh`.
- Aun asi el nombre salia `T1I0M1`: `formatVa` (HLE de libc) **descartaba**
  flags y ancho. Se corrigio para aplicar `%0Nd`/`%Nd` en `d/i/u/x/X`.

Resultado medido:

```
[WAD] type(t3)=1 base='T1I0M001'
[OPEN] RA=0x00017A10 'T1I0M001.WAD' -> idx=140
```

El juego ya no se detiene en el audio y corre ~650 frames.

### Lectura del WAD de música

`T1I0M001.WAD` (1.738.752 bytes, LBA 12547) se abre y el lector del anillo
avanza (`d8a0` 12585 → 14616, `d8b4`/`d8c8` en sincronía) con el mismo esquema
del loader. El juego pide **4 bytes por llamada** (`size=4`) y sigue leyendo
mas alla del final del miembro (LBA 13396), en un bucle de chunks que no
termina. Es el siguiente bloqueo a analizar: el llamador es `FUN_00017754`
sobre `FUN_00010CDC`.

Estado: ~6600 frames, VSync callback activo, sin geometria GPU ni frame
visible.

El WAD es un contenedor de chunks con magics de 4 letras (`XSPT`, `SPSX`,
`TPSX`, `PORT`, `END `); el parser (`FUN_00017754`) lee 4 bytes por chunk y
sale al ver `END `. En el fichero solo aparece **un** magic (`XSPT` en 0x04,
tamano 0x3014, 6 entradas) y ningun `END `, asi que el bucle no termina y el
lector del anillo sigue mas alla del final del miembro (LBA 14616 > 13396).
Siguiente paso: entender el formato real del contenedor (indice de chunks) o
si el parser espera otro offset de inicio.

El `switch` de magics compara el valor **little-endian** de los 4 bytes y
reconoce `PORT` (`0x504F5254`), `END ` (`0x454E4420`), `SPSX` (`0x53505358`),
`UNIF` (`0x554E4946`) y otros. El default (`0x191F4`) descarta el chunk con
`FUN_00010F18(size)` y, si `size > 0x20`, imprime `"Wad error"` (en `0x779BC`)
y ejecuta el halt `FUN_0001108C`. Como en la traza no aparece ni el mensaje ni
el halt, el magic leido no es `XSPT` (0x54505358 no esta en el arbol) o el
flujo entra por otra rama.

Instrumentado con `HP1_TRACE_CHUNK` en el punto donde el parser ya leyo magic y
tamano:

```
[CHUNK] #1 magic=0x00000000 size=0 fin=0
[CHUNK] #2 magic=0x00000000 size=0 fin=0
...
```

El parser recibe **ceros**: el lector del anillo le entrega 0. El chunk `END `
existe en el fichero (u32 LE `0x454E4420`, bytes `20 44 4E 45`, en el offset
`0x9560` del miembro), pero el parser nunca lo ve porque las lecturas de 4
bytes vuelven vacias.

Causa medida: **nadie llena el anillo del overlay**. Con `PS1_CD_DEBUG`:

- `CD_getsector` se llama **0 veces** (el overlay no usa la ruta DMA).
- El overlay pide los sectores con `CdControlB(0x06)` (`RA=0x10D94`,
  `gp=0x7759C`, tabla `0x77700`), pero el HLE copy de `bios.cpp` solo copia
  cuando `cdDestPtr` viene de `CdRead`/rama nativa.
- La rama nativa del HLE estaba desactivada (`PS1_CD_NATIVE_RING`).

Se probo a activarla para ambos motores: el overlay recibe datos, pero el
**loader deja de avanzar** (el `gp` del loader es `0x10D5E4` y su anillo ya
lo llena el HLE copy de `CdRead`). El cambio se revirtio para no romper la
ruta que funciona. Siguiente paso: copiar el sector al anillo del overlay sin
tocar el del loader (p. ej. en su read callback `0x10041C`/equivalente, o
detectando la tabla `0x77700`).

Segundo intento (array normal, sin `initializer_list` temporal): activar la
rama nativa solo cuando `gp != 0x10D5E4`. El overlay recibe la copia, pero el
juego **deja de llegar al `open`** (se queda antes de `REFLECT.DAT`), asi que
el punto de copia no es `CdControlB`: hay que hacerlo en el read callback del
overlay (`0x10950`) o en su data callback (`0x109A4`). Cambio revertido; el
arranque vuelve a encadenar `REFLECT.DAT` -> `FESOUND.WAD` -> `ENGLISH.BIN` ->
`FETHUND.WAD` -> `T1I0M001.WAD`.

El init del overlay es `FUN_000109A4` (equivalente a `FUN_00100470` del
loader): `CdInit`, `CdSearchFile(POTTER.DIR)`, lee count+tabla, y registra
`CdReadyCallback(0x108AC)` + `CdReadCallback(0x10950)`. El anillo lo debe
llenar el "BIOS" (en hardware el handler interno de libcd); en el runtime eso
es el HLE copy de `bios.cpp`, que necesita `cdDestPtr`. Por eso el siguiente
paso es asignar ese destino en el read callback del overlay y no en
`CdControlB`.

Tercer intento: activar la rama nativa solo cuando `r18 == 0x77700` (la tabla
del anillo del overlay) y usar `gp+0x59C` como indice. Resultado: el juego se
queda tras `REFLECT.DAT` (no llega a `FESOUND.WAD`), asi que la copia en
`CdControlB` interfiere tambien con el propio lector del overlay. Revertido.

Estado estable (verificado): `REFLECT.DAT` -> `FESOUND.WAD` -> `ENGLISH.BIN`
-> `FETHUND.WAD` -> `T1I0M001.WAD`, ~1220 frames, sin errores de apertura.

### G3: la VM del motor se desalinea

Con el anillo ya lleno (`HP1_RING_FILL=1`) el juego carga el WAD y entra en el
motor, pero `FUN_00035CD4` (frame) se ejecuta **una sola vez**: el primer
frame no completa. La VM (`FUN_00036EC8`) ejecuta 400+ opcodes y el PC
retrocede (`0xB9314` -> `0xB91CC`), y en la traza aparecen opcodes
**invalidos**:

```
[VM] op=0xF974 op=0xF923 op=0x7818 op=0x1000
```

Los "opcodes invalidos" eran un **artefacto de la traza**: leia `pc-4`, que
en instrucciones de longitud variable son sus argumentos, no el opcode. El
volcado del bytecode en el heap lo confirma (`000000B2 000000CF 000000E2
FFFFF974 ...` son opcode + argumentos). La VM **no** se desalinea.

Lo que si ocurre: el PC oscila entre `0xB91xx` y `0xB93xx` (salto atras), es
decir el script esta en un **bucle de espera** y el frame del motor no
completa. El input scriptado no lo desbloquea, asi que probablemente espera un
flag interno o un evento que el runtime no entrega.

Siguiente: localizar el salto que desalinea el PC (opcode de branch/loop) y
comprobar si el recompilado de la VM maneja bien `CALL_INDIRECT_AT`.
El anillo del overlay sigue sin llenarse porque el unico punto que copia
(HLE copy de `bios.cpp`) requiere `cdDestPtr`, y asignarlo en `CdControlB`
altera el arranque.


## Limitaciones del toolchain de overlays

El camino de overlays de PS1Recomp (commit `49c4a51`) tiene tres limitaciones
para este juego:

1. **Tamaños de función:** el recompilador de overlays calcula el tamaño por
   distancia a la siguiente dirección. Si la lista contiene datos, el código
   generado incluye llamadas basura (`func_0FE8...`). Se parcheó localmente
   para aceptar un array `sizes` y se usaron los tamaños del config del
   analizador.
2. **Nombres de llamada:** las funciones de overlay se emiten como
   `overlay_EURO2__<addr>`, pero las llamadas directas usan `func_<addr>`.
   Se añadió un post-proceso local que genera envoltorios.
3. **HLE dentro del overlay:** el camino de overlays no aplica
   `[[hle_functions]]`. El post-proceso local redirige las funciones `libcd`
   que el runtime implementa (`CD_init`, `CD_cw`, `CD_sync`, `CdRead`, …) a
   `psyq_dispatch`; el resto se convierte en `recomp_dispatch` (fallo visible)
   o se deja nativo si es una función pura.

Ninguno de estos parches está en el repositorio como dependencia: son
alteraciones locales del vendor para el PoC. Cualquier resultado debe
reproducirse con los scripts locales y documentarse.

## Qué demuestra y qué no

**Demuestra:**

- PS1Recomp acepta un PS-X EXE PAL de HP1.
- Detecta 1.556 funciones y 103 firmas PSY-Q.
- Genera 5,8 MB de C++ y el runtime lo compila y enlaza.
- El código recompilado se ejecuta y alcanza llamadas reales del juego.
- El loader real ejecuta init de CD/GPU, lee sectores con su anillo y ejecuta
  los callbacks `CdRead`/`CdData` del juego.

**No demuestra todavía:**

- Que el loader real haga `Setloc` al fichero correcto y salte al overlay.
- Que el juego llegue al título o a una escena.
- Que la GPU/SPU/CD-ROM reproduzcan el comportamiento original.
- Que los overlays/carga desde disco funcionen.
- Paridad visual, de audio o de gameplay.
- Que psxrecomp sea mejor o peor: no se ha probado.

## Próximos pasos

1. Determinar qué fichero/tamaño espera el lector del loader y por qué no hace
   `Setloc`; comparar con una traza de DuckStation/PCSX-Redux de la misma
   secuencia (LBA 16 → 18 → fichero).
2. Resolver el puntero `0x83142` del callback `func_00108724` (probablemente
   una función del overlay o de un fichero que aún no se ha cargado).
3. Si el file system nativo sigue sin cooperar, precargar `POTTER.DIR`/
   `EURO2.GAM` y sustituir el lector por HLE a nivel de fichero.
4. Comparar con psxrecomp (BIOS retail u OpenBIOS) en igualdad de condiciones
   antes de cerrar ADR-0002.
5. Implementar la prueba diferencial de una función pequeña y después una traza
   de gameplay hasta el primer frame.

## G3: bucle del script localizado (2026-11-16)

`HP1_TRACE_VMJMP` detecta los saltos atrás de la VM del motor:

```
[VMJMP] 0x000B9208 -> 0x000B8CB8  (op_prev=0x0011)   x N
```

El opcode **`0x11`** (handler `0x3EF38`) es un **salto incondicional
relativo**: `pc += arg * 4`. El script recorre `0xB8CB8..0xB9208` y vuelve a
saltar: es un `while(1)` cuya condición de salida (un `if`/branch dentro del
cuerpo) nunca se cumple en el runtime.

El bytecode cargado en `0xB9314` coincide **exactamente** con el WAD en
`0x7998` (chunk `XSPD`), así que no hay corrupción ni desalineación.

Siguiente: identificar el branch condicional del cuerpo y el flag que
comprueba (input, contador de frame o estado del motor).

## G3: causa raíz en las tablas de salto del overlay (2026-11-16)

La VM sí avanzaba, pero perdía su tabla de handlers a los pocos opcodes. La
traza `HP1_TRACE_VMTAB` lo hace visible:

```
[VMTAB] #1 pc=0x000B9314 r17=0x0006B090 t17=0x0003E7B4 ...
[VMTAB] #2 pc=0x000B9320 r17=0x0006B090 t17=0x0003E7B4 ...
[VMTAB] #3 pc=0x000B9324 r17=0x0006B090 ...
[VMTAB] #4 pc=0x000B9328 r17=0x000D5168 t17=0x000B9328 ...
```

`r17` es la base de la tabla de handlers (`0x6B090`); en el opcode `#3`
(`0x07`, argumento `0x58`) pasa a `0xD5168`, que es el **contexto de la VM**.
El handler `0x07` llama a `FUN_0003C8F4`, un despachador por tabla:

```
lui  r2, 0x7
addiu r2, r2, 0x66F4     ; tabla en 0x766F4
sll  r3, r6, 2           ; r6 = argumento
addu r3, r3, r2
lw   r2, 0(r3)           ; destino
jr   r2
```

La tabla tiene **176 entradas**, todas dentro de `FUN_0003C8F4`. El
recompilador solo recuperó **37** etiquetas internas en la ruta de overlays
(`in-function labels (37 entries)`), así que el destino `0x58` (`0x3D1D8`) no
estaba emitido. El fallback `JUMP_INDIRECT` llama a `recomp_dispatch` y
**retorna de la función sin restaurar el marco**: `r17`, `r16`, `r31` y `r29`
quedan con los valores del callee. El `r17` corrupto convierte cada lookup
posterior en una lectura de palabras del script, y el intérprete ejecuta
basura hasta el `while(1)`.

### Arreglo

`ps1Recomp/src/main.cpp` incorpora `detectOverlayJumpTable`: una variante de
`detectJumpTable` para overlays, que

- lee las entradas del **imagen del overlay** (direcciones sin relocalizar,
  no KSEG0), y
- recorre la tabla hasta que una entrada sale de la función (la tabla está
  seguida de rodata, así que el límite es inequívoco).

La ruta de overlays marca cada destino como `isLabelTarget` y registra el
`JumpTableEntry`; el emisor genera una `switch` estática. La función
`0x3C8F4` pasa de 37 a **176 entradas** y el `r17` se conserva.

### Estado tras el arreglo

La VM recorre los 8 casos del script por frame (`0xB8CB8`, `0xB8D54`,
`0xB8DF4`, ... `0xB9100`). El frame del motor `FUN_00035CD4` corre **1200+
veces en 15 s** y el modo estricto (sin `PS1_DISPATCH_PERMISSIVE`) ya no
aborta. El decodificador STR/MDEC usaba funciones que el analizador parte en
fronteras incorrectas; se añadieron a mano al TOML `0x54BC4`, `0x54C54`,
`0x30A70`, `0x30A28` y `0x30A8C`, y la intro deja de bloquear.

La traza de entidades muestra el bloqueo inmediato: la entidad `0xD5168`
tiene `[+156] = 0x2` y el motor solo la renderiza si está el bit `0x40000`.
Forzando `[0xD5168+156] = 0x40006` con `PS1_POKE`, la OT pasa de 4 a
**66 `0x64` + 5 `0x66`** y el GPU procesa ~1,3M `0x64`, ~3,6M `0x3C` y
~1,4M `0xE1` en 25 s. La ruta de render funciona.

Con los workarounds `HP1_MOVIE_ZERO_LBA=241521`, `HP1_TICK_TIMER` y
`HP1_PAD_BRIDGE` la intro termina, el timer `0x78A9C` avanza (`0x100`,
`0x200`, ...) y el input provoca una transición: la lista de entidades pasa
de `0xD5168` a `0xDC1E8/0xDC07C`. La OT en `call#500` tiene **238 `0x3C` +
76 `0x64` + 6 `0x34`** y 81 draw modes; el GPU procesa millones de
comandos.

El framebuffer sigue negro porque no se llama a `LoadImage` ni se emite
`GP0 0xA0`: no hay subida de texturas. `DrawOTag` se llama desde
`FUN_000141C4` (`ra=0x141F8`); el OT está en `0x80154`/`0x81154`. No hay
frame visible todavía.

Siguiente: mapear el `LoadImage` del juego al HLE o corregir la subida de
texturas; después, verificar la transición al nivel. El `0x40000` no lo pone
el script actual.

Pista abierta: `HookEntryInt`/`SysEnqIntRP`. El juego registra dos entradas
(`a0=0x10B418` y `a0=0x6EA94`, `a1=0x41A`); el HLE no despacha la cadena.
El struct contiene `0x1012A0`/`0x58654`, `0x10C3F8`/`0x6FA74` y
`0x807FFFF0`. No está confirmado cuál es el handler real; el tick del timer
podría estar ahí.

Riesgo documentado: añadir funciones a mano es un parche de bring-up, no una
solución al algoritmo de detección de fronteras del analizador. La lista
persistente está en `ps1recomp/hp1_recomp4.toml`.

### Diagnóstico de texturas (2026-11-16)

- `HP1_DEBUG_SCREEN_FILL=1` pinta un `FillRect` azul de 64×64 antes del
  snapshot. Las capturas muestran exactamente 4096 píxeles no negros: el
  display, el rasterizado y el snapshot funcionan.
- Los draw modes `0xE1` usan las páginas `(704,0)`, `(768,0)`, `(832,0)`,
  `(896,0)`, `(960,0)`, `(768,256)`, `(832,256)`, `(896,256)` y `(960,256)`.
  La VRAM y los CLUTs están a cero.
- `FUN_00023450` es un despachador de assets, no el uploader de texturas.
  Forzarlo desde el bucle principal con argumentos falsos (`a1=2`) no llega
  al caso de textura y no emite `GP0 0xA0`.
- El uploader real sigue pendiente: hay que ejecutar el caso de textura del
  despachador o el `LoadImage` del loader/GPU init. Evidencia en
  `local/artifacts/captures/shots_debug/` y
  `local/artifacts/logs/runtime/runtime_debugfill.log`.
- El relleno de la mitad derecha desde el VBlank
  (`HP1_DEBUG_TEXPAGE_FILL`) no fue concluyente: la inyección GP0 se mezcla
  con el stream del juego y/o se recorta por el drawing area. Se retiró; la
  evidencia negativa queda en `captures/shots_texfill*`.

### LoadImage del loader y pila de 8 MB (2026-11-16)

- El loader usa `func_00102E44` como `LoadImage` de PsyQ. Su `RECT` se pasa
  en la pila; con la pila original queda en `0x807FFF78`.
- El boot EXE trae `[0x10C7B0] = 0x800000`; `__start` calcula
  `sp = ([0x10C7B0] - 16) | 0x80000000 = 0x807FFFF0`, fuera de los 2 MB del
  runtime. El `RECT` y los frames de pila dejan de ser fiables.
- `main_host` fija `[0x10C7B0] = 0x00200000` (`sp=0x801FFFF0`),
  `[0x10C4FC] = 512` y `[0x10C4FE] = 240` (clamp de `LoadImage`).
- El `LoadImage` recompilado seguía corrompiendo el `RECT`; se sustituyó por
  HLE `libgpu_LoadImage` para `0x00102E44` en `build_loader.sh`.
- Resultado: 2 llamadas, 2 `GP0 0xA0` y **123.072 palabras** al GPU (antes
  218). La fuente `0x129890` está a cero: el loader no llena el buffer de la
  pantalla de carga.
- El reader `func_001007E0` es HLE `hp1_loader_read`: copia `LEGAL.IMG`
  (miembro de `POTTER.DAT`, offset 1.392.640, 245.760 bytes) directamente a
  `0x129890`. La pantalla legal/loading ya se ve.

### Texturas del overlay y bloque `info` de libgpu (2026-11-16)

- El overlay sube texturas con `0x5A2B0`, su propio `LoadImage`: escribe
  `GP0 0xA0` directamente y recorta `w/h` contra el bloque `info` de libgpu
  (`version` 0x6FB56, `w` 0x6FB58, `h` 0x6FB5A).
- `ResetGraph` está hleado y no inicializaba ese bloque: `info.w/h = 0`
  reducía **todas** las subidas a 0×0. El síntoma era VRAM de texturas a
  cero pese a que el uploader se ejecutaba (436 llamadas).
- Fix: `[timing] gpu_info_addr = "0x6FB56"` en el runtime; `hle_ResetGraph`
  escribe `version=0`, `w=1024`, `h=512`. Resultado: **449 `GP0 0xA0`**,
  449 transferencias CPU→VRAM, 192.362 píxeles de textura y el título
  (logo, nubes, menú) dibujado. Evidencia en `captures/textures/` y
  `captures/vram/vram_tex420.ppm`.

### Tablas BIOS, pila del juego y pad (2026-11-16)

- La pila real del juego es `0x801FFFF0`: el valor de 8 MB del loader se
  decodifica con 21 bits y cae en el tope de los 2 MB. Crece sobre las
  tablas A0/B0/C0 que el runtime colocaba en `0x1FFB00..0x200000` y borraba
  la B0, rompiendo `GetB0Table()` y con él `InitPAD`/`StartPAD`.
- Las tablas se mueven a **ROM BIOS** (`0x1FC40000`: A0 0x300, B0 0x180,
  C0 0x80); `K0/K1` apuntan allí. La pila queda intacta.
- `JOY_DATA` (`0x1F801040`) se enruta también en `read8`/`write8`: PsyQ
  libpad lo usa byte a byte, y antes los writes de 8 bits se descartaban.
- El frontend solo marca el puerto conectado cuando `PadGetState` (0x5D3CC)
  devuelve != 0 y `PadState` (0x5D2CC) devuelve **7**. El state machine de
  libpad va por timer/SIO y no corre en este runtime, así que devolvían 0.
  Se HLE-an (`hp1_pad_state`, `hp1_pad_state2` → 7).
- `HP1_PAD_BRIDGE=1` escribe los botones activo-alto del host en el struct
  del puerto (`0x78CDC+6`, `0x78D10+6`); el driver genera `~botones` en
  `0x78D48`. El mensaje "Controlador no encontrado en el puerto 1"
  desaparece y el menú responde a Start/Cross.

### Sincronización de VSync, tarjeta y carga del nivel (2026-11-16)

- El wrapper de VSync del juego (`0x5B59C`) espera a que **cambie el bit 31
  de GPUSTAT** (campo/interlace). El runtime lo dejaba fijo; ahora
  `GPU::toggleField()` lo alterna en cada VBlank. También espera el contador
  `[0x70A38]`, incrementado por el handler `0x62C58`.
- `0x62C58` se registra con la `InterruptCallback` estática del overlay
  (`0x58894`), cuya tabla vive en RAM de juego (`0x6EA60`). Como el runtime
  no la veía, el VBlank refleja `[0x6EA60]` en
  `psyq_state().intrCallback[0]` una vez por frame.
- El bucle de espera de `0x5B714` cuenta iteraciones: `<< 15` se agotaba
  antes de los 16,6 ms y el juego imprimía "VSync: timeout" miles de veces.
  `fix_overlay_names.py` lo sube a `<< 20` (workaround de timing).
- Memory card: `cardRequest` entregaba `F4000001` y `F0000011`, pero el
  juego abre y espera **`F0000009` (SwCARD)**; sin ese evento se quedaba en
  `B0:0A waitEvent`. Añadido el trigger.
- Con esas piezas, "Empezar partida" carga el nivel: se ve la sala 3D con
  ventana, emblema y HUD, con texturas. Evidencia en
  `local/artifacts/captures/gameplay/`.

### Pantallas de carga y memory card (2026-11-16)

- La sala con el emblema y la línea decorativa es una de las **28 pantallas
  `LOAD1.IMG`…`LOAD28.IMG`**, no un menú de tarjeta. El juego las cicla
  mientras descarga los WAD del nivel.
- La memory card se **inicializa** (`InitCARD`/`StartCARD`, eventos
  `F0000009`/`F0000011`) pero no se accede a ella: 0 lecturas, 0 `B0:5C/5D`,
  0 tráfico SIO. El bloqueo no es la tarjeta.
- La carga es **CD-bound**: ~55 sectores/s con el tick por VBlank; el nivel
  encadena `T1I0M000` (6 MB), `T1I0M001` (1,7 MB), `T1I0M002` (5,9 MB),
  `T1L1M000` (4,4 MB) y `T1L1M001` (14 MB), ~33k+ sectores.
- Aceleradores de bring-up: `PS1_CD_TICKS_PER_FRAME=4` +
  `PS1_CD_PUMP_BUDGET=4` (4× sin tocar el pacing) y `PS1_TURBO=N` (N× el
  pump completo; 8× corrompe la geometría).
- Reset de input `0x12D74`: deja `current`/`previous` en `0xFFFF`; con 0 el
  detector `0x13A20` generaba un flanco falso `0xFFFF` ("todos los
  botones") en cada transición.
- Eventos: `spec` es una **máscara** (`EvSpINT=0x20`, `EvSpIOE=0x04`), no un
  valor exacto; `triggerEvent` comparaba por igualdad y perdía los eventos
  abiertos con máscara. Corregido a `(ev.specId & specId) != 0`.
- Tarjeta: el juego abre `SwCARD` con spec `0x20` (EvSpINT) y espera ese
  bit; `cardRequest` solo entregaba `0x04` (EvSpIOE). Ahora entrega
  `spec | 0x20`. Aun así el juego **no emite** ninguna operación de tarjeta
  (0 `B0:4E/4F/5C/5D`, 0 SIO): la pantalla de carga no es una espera de
  tarjeta.
- La carga no termina dentro de 15 min a 1x (LBA 43509, ~55 sectores/s);
  el juego entra en un bucle de lectura/`memcpy` (`A0:2F`) y en turbo acaba
  en `CPU Exception 9` en `0x5B274` (reset del overlay).
- `PS1_CD_CONTINUOUS` (avanzar el CD desde los yields) lee **todo el disco**
  (LBA 260.518) en 2 min: el stream no tiene límite de longitud. El
  `ReadN` del controlador no conoce el tamaño del fichero; la libcd estática
  del overlay gestiona el corte y nuestro HLE no lo replica.
- `hp1_note_open` registra el último miembro abierto y `HP1_MEMBER_GUARD`
  intenta detener el CD en su LBA final. **No sirve**: el loader lee un
  bloque contiguo que cruza varios miembros (`T1I0M001` → `T1I0M002`), y el
  corte lo atasca en la pantalla negra. El guard queda desactivado por
  defecto; el registro de `open` se mantiene para diagnóstico.
- Estado actual: sin guard, la carga vuelve a avanzar (LBA 13945 en 90 s),
  pero es un flujo enorme y lento.
- `StSetStream` (0x62930) se llama **una sola vez** con argumentos
  `(1, 1, 0x0FFFFFFF, 0)`; no lleva el rango del fichero. El corte real lo
  gestiona la libcd estática del overlay con `StSetRing`/`StGetNext` y el
  lector `0x10CDC`, no una longitud de stream visible en el controlador.
- HLE del lector `0x10CDC` (`HP1_OVERLAY_READ_HLE=1`): `hp1_note_open`
  registra el miembro y `hp1_overlay_read_fast` copia su contenido desde
  `POTTER.DAT`. Los ficheros pequeños (REFLECT.DAT, FESOUND.WAD,
  ENGLISH.BIN) se sirven correctamente y sin anillo. La lectura **cruda**
  del directorio (miembro vacío) cae al lector original con fallback.
- El loader del WAD `0x17754` abre `T1I0M000.WAD` y **sí** llama a
  `0x10CDC`; el corte de la traza anterior era un muestreo (`% 500`) que
  ocultaba las lecturas. Secuencia real del WAD (HLE): magic 4 B, tamaño
  4 B, tipo 4 B y bloques de 35408/306468/9952/36712 B hasta 388.624 B;
  después el juego pasa a las pantallas de carga (`FORKLIGT.IMG`,
  `PLAYGAME.IMG`, `PLAYQUID.IMG`, `SP_TEXT.IMG`).

### Causa raíz del bloqueo del CD (2026-11-16)

Tres defectos encadenados, todos en el runtime:

1. **El *pump* no alimentaba el streaming de libcd.** En
   `Bios::drainPendingCallbacksSlow` el avance del controlador estaba
   condicionado a `psyq_state().cdRemaining != 0`, que solo existe para las
   lecturas lanzadas por el HLE de `CdRead`. HP1 hace streaming con
   `CdControlB(6)` desde la libcd del overlay: sin contador HLE el *pump*
   paraba la unidad (`stopReading`) tras el primer sector y la carga caía a
   ~1 sector por VBlank. Ahora se alimenta mientras el controlador esté en
   `ReadingData` y la lectura no venga de `CdRead`
   (`CdromController::hleMetered()`).
2. **Sin backpressure el *pump* leía el disco entero.** El
   `hp1_cd_fill_ring` inyectado en el callback `0x10950` consumía un sector
   por INT1 aunque el anillo del juego estuviera lleno, así que la unidad
   nunca se detenía: 2.600.000+ INT1 y LBA 260.518 en 25 s. Ahora el fill no
   consume con el anillo lleno (`[0x78B34] != 0`) y el *pump* **no hace ACK
   de un sector que nadie consumió**; la unidad queda *gated* en
   `waitingForAck_` y el juego la reanuda con su siguiente `CdlReadN`
   (que lleva la posición explícita).
3. **Índice del anillo.** La inyección pasaba `0x78B38` fijo; ahora usa
   `[r28+5532]`, que es exactamente esa dirección (`r28 = 0x7759C`), para
   que el índice venga del propio estado del juego y no duplique la
   constante.

4. **Ritmo del *pump*.** El recompilador inyecta
   `drainPendingCallbacks()` en cada salto hacia atrás, y el bucle de copia
   byte a byte del lector (`0x10CDC`) tiene 2048 *yields* por sector.
   Avanzar un sector por *drain* llenaba el anillo de 16 durante la copia
   de **un solo** sector; el lector lo ve lleno, hace `CdlPause` + `CdlReadN`
   y lo descarta. Medido: 64 rellenos por cada 4 LBA nuevos, es decir, cada
   sector se releía **16 veces** (la carga se volvía 16× más lenta, no
   incorrecta). Ahora el streaming solo llama a `tick(0)` en el *drain*: el
   avance lo marca el *tick* de VBlank (ritmo real de la unidad) y el anillo
   se mantiene entre 1 y 2 sectores.

Con (1)+(2) `ENGLISH.BIN` (8988 B) y `SPANISH.BIN` (10.118 B) se leen
completos y correctos, y el WAD avanza de forma monótona con el anillo
usado como ventana de 16 sectores.

### HLE del lector: estado

`HP1_OVERLAY_READ_HLE=1` sirve el miembro completo desde `POTTER.DAT` sin
tocar el CD y es la vía rápida para cerrar la carga: el WAD se lee entero
por bloques y el juego encadena las pantallas de carga. La traza
`HP1_TRACE_OVERLAYREAD` imprime ahora **antes** de copiar
(`[OVREAD-IN]`) y un tamaño absurdo se recorta a 16 MiB con aviso, para que
una cabecera corrupta no esconda el fallo en un bucle de ceros.

### Máquina de estados PAL (2026-11-16)

El `RESEARCH.md` del proyecto de referencia da la tabla de estados del build
USA. En EURO2 los desplazamientos son **+4**: el coordinador del *state 3*
es `0x264F8` (no `0x264F4`) y su ruta por frame `0x2702C` (no `0x27028`).
El **estado activo está en `0x7759C`** (`[r28+0]`, con `r28 = 0x7759C`), no
en `0x775DC` como en USA.

Traza `HP1_TRACE_STATE` (cada 60 frames, vía `PS1_METRICS` no; es un print
directo del runtime):

| frames | estado | pantalla |
|---|---|---|
| 60–960 | 11 | título (Hedwig/nubes) |
| 1020–1380 | 2 | menú principal |
| 1440+ | 6 | prólogo en motor (Hedwig) |

El coordinador `0x264F8` lee `[0x7759C]` y despacha por comparación directa
(3, 4, 5…), igual que el build USA. El estado 6 llama a `0x26868` (update,
34 líneas: limpia flags, `0x25F08`, `0x4C6B0`, `0x26738`, `0x267C0`,
`0x25D1C`, dos esperas de VSync) y a `0x27780` (render: `0x2702C`, 531
líneas con 42 llamadas, entre ellas `0x1A048` ×5 y `0x36A64`).

**Las capturas de VRAM hay que recortarlas en el área de display.** El
juego alterna `GP1(0x05)` entre `(0,0)` y `(0,256)`; el búfer inactivo se
reutiliza como página de textura y parece "basura". Con el recorte correcto
(`320x240+0+0` o `+0+256`) los frames 2.000–10.000 muestran el prólogo
**sin corrupción**. Traza: `HP1_TRACE_DISPLAY`.

### Corrupción del estado por desbordamiento del pool de primitivas

Traza `PS1_WATCH_RANGE_LO=0x7759C PS1_WATCH_RANGE_HI=0x775A4` (el runtime ya
tenía `PS1_WATCH_RANGE_*` con backtrace) sobre el estado principal:

```
[WATCH] write8 0x0007759C = 0x80
[WATCH] write8 0x0007759D = 0x00
[WATCH] write8 0x0007759E = 0x1F
[WATCH] write8 0x0007759F = 0x01      -> estado = 0x011F0080
[WATCH] write16/32 0x000775A0 = 0x0227758C
```

Backtrace del escritor:

```
watchWrite
overlay_EURO2__00011D4C   (asigna/enlaza primitiva de 20 bytes)
overlay_EURO2__00012660   (render de sprites/texto)
overlay_EURO2__00027780   (handler de render del estado 6)
```

`0x11D4C` toma el puntero de primitiva de una **tabla de pools** en
`0x78E38` indexada por `[0x77830]` (0/1, doble búfer), escribe la primitiva
de 20 bytes y avanza el puntero. Tras ~9.000 frames en el estado 6 ese
puntero llega a `0x7759C` y machaca el estado y los globales contiguos; a
partir de ahí el juego despacha punteros basura
(`[DISPATCH] Unknown target: 0x66ECECEC`) y se queda en bucle.

Medido: la corrupción aparece de forma **intermitente** entre los frames
10.200 y 11.760 (tres ejecuciones), pero una cuarta llegó a 15.420 sin
corromperse, así que depende del *timing*, no de un contador de juego. Es
**persistente** cuando ocurre (el estado queda en `0x02278788` /
`0xE100028A`, palabras de comando GP0, más el patrón `0x66666666`).

Workaround de PoC: `HP1_STATE_GUARD=1` conserva el último valor válido
(0-14) del estado en el *tick* de VBlank. No corrige el desbordamiento; solo
sirve para medir si el estado es lo único que impide avanzar.

### Dónde se queda el prólogo (última medición)

Ejecución de 262 s con los datos ya correctos (`HP1_STATE_GUARD=1`):

| frames | pantalla |
|---|---|
| 1.500–10.000 | prólogo (Hedwig sobre nubes), animado |
| 12.000 | **negro** (fundido) |
| 12.000–15.420 | negro, estado 6, **cero E/S** |

En esa ventana no hay ni un `open` de miembro, ni una lectura de CD, ni una
apertura ISO, ni actividad MDEC: el juego no está esperando datos, espera
un **evento o contador interno** que no llega. Los candidatos son el final
del audio (SPU/CD-XA) o un contador ligado a VSync/IRQ del prólogo. Es el
punto exacto donde continuar.

### Siguiente

- Confirmar si el desbordamiento del pool es un *leak* (falta un reset por
  frame) o si el juego emite más primitivas de las que caben; el candidato es
  el reinicio del puntero de pool al alternar `[0x77830]`.
- Después: escena jugable, interacción (cámara/HUD) y audio.

## Máquina de estados PAL y pantalla de tarjeta (2026-11-19)

El build USA documentado en `RESEARCH.md` no comparte direcciones con EURO2.
Mapa verificado del build PAL:

| Elemento | Dirección |
|---|---|
| estado activo / guardado / marca de tiempo | `0x7759C` / `0x775A4` / `0x775AC` |
| tabla de **paso** (15 entradas) | `0x6AF3C` |
| tabla de **entrada** (una vez por cambio) | `0x6AF78` |
| tabla **por frame** (15 entradas) | `0x6AFB4` |
| `gp` del overlay | `0x7759C` |
| callback de efecto / terminado / progreso / paso | `0x78984` / `0x78188` / `0x7818C` / `0x78190` |
| id de pantalla / flag de carga | `0x7C7A8` / `0x7842C` |
| tabla de pantallas (35) | `0x76390` |
| opcodes Strategy: tabla baja (69) / alta | `0x6B7A0` / `0x6B090` |

Bucle principal `0x10000`: `0x10140` llama `table2[estado]` (entrada); el
bucle interno `0x101B8` ejecuta `0x10710` (pad + efecto), `table3[estado]`
(por frame) y `table1[estado]` (paso); repite hasta que el paso devuelve 1.

### El paso del estado 6 no puede completar la transición

`0x25108` sólo aplica `0x7759C = 0x775A4` si `[0x78984] != 0` **y**
`[0x78188] != 0`. El efecto se actualiza antes (`0x10710` → `0x2A284` →
`0x2A234`) y al terminar `0x28744` pone `done=1` y **borra** `0x78984`.
Volcado de RAM en el frame 12.500: `state=6 saved=3 callback=0 done=1
progress=-81`, por lo que el paso toma siempre la rama `0x24D38` y nunca
escribe el estado. `HP1_FORCE_TRANSITION=1` aplica el estado guardado una vez
y confirma que la ruta siguiente funciona: `LOAD14.IMG` + `T1L1M008.WAD`.

### La imagen del bloqueo

Capturas deterministas (`PS1_SHOT_EVERY`) muestran que el juego no está en un
fundido negro: dibuja el prólogo (nubes y Hedwig) con el rótulo
**«Comprobando TARJETA DE MEMORIA»** y congela la imagen. La tarjeta responde
(`_card_info` ×3, `_card_write` sector `0x3F`, eventos SwCARD/HwCARD), pero
el juego no avanza.

### Corrección del detector de tablas de punteros

`0x318BC` despacha por una tabla de 35 punteros en `0x76390` cuyas entradas
son etiquetas interiores de la propia función (`0x319DC` = pantalla 0).
`detectOverlayJumpTable` elegía el `lui` del primer operando del `addu` (el
que carga el id de pantalla) en lugar del que construye la tabla, y producía
una dirección fuera de la imagen. Ahora prueba ambos operandos y valida el
rango; la tabla se emite como `switch table (30 entradas)`. Efecto medido:
cero `[DISPATCH] Unknown target` (antes 5+ por frame).

### Corrección: el efecto deja de actualizarse

La traza `HP1_TRACE_EFFECT` (cada 60 frames) muestra que desde la entrada al
estado 6 el callback de efecto (`0x2A234`) queda instalado con `done=0` y el
progreso congelado en `-17` hasta el frame 13.920. Una sola actualización lo
completaría, así que **`0x2A284` deja de llamarse**: el juego no está en la
carrera del paso `0x25108`, está parado antes del bucle interno. La pila de
stall en esa fase es `0x10000 → 0x1150C → 0x5B59C → 0x5B714`, la puerta
`0x26088` del bucle externo esperando VSync. El siguiente paso es identificar
qué contador espera esa puerta (`[0x6FCD0]`, `[0x6FCD4]`, `[0x6FCDC]`) frente
a `[0x70A38]`, que sí avanza.


## Banco de pruebas visual con Godot (2026-11-22)

El diagnóstico del frame se hacía con estadísticas ad-hoc (ImageMagick, Python)
y capturas manuales. Para hacerlo repetible se añadió un proyecto Godot
(`hp1-godot/`) con el MCP **`godot-ai`** (47 herramientas) y una herramienta
headless propia, `tools/vram_report.gd`.

### Papel de cada pieza

| Pieza | Papel |
|---|---|
| Runtime nativo (`hp1-native`) | Fuente de verdad: `PS1_METRICS`, volcados de VRAM/RAM y trazas `HP1_TRACE_*`. |
| `PS1_VRAM_DUMP_PATH`, `PS1_SHOT_EVERY`, `PS1_RAM_DUMP_FRAME` | Artefactos deterministas por frame. |
| `tools/vram_report.gd` (Godot headless) | Informe por frame: `nonblack`, `luma`, `diff`, por página de display. |
| `godot-ai` (MCP) | Construir/editar escenas y scripts del inspector desde el agente. |
| `frame inspector` (siguiente) | Vista interactiva de los dos búferes + diff + RAM asociada. |

### Ejemplo de informe

```
shot_09000.ppm  page0  nonblack= 99.9%  luma= 23.7  diff=n/a
shot_10000.ppm  page0  nonblack= 99.9%  luma= 22.8  diff=96.4%
shot_12000.ppm  page0  nonblack=  0.0%  luma=  0.0  diff=100.0%
shot_14000.ppm  page0  nonblack=  0.0%  luma=  0.0  diff=  0.0%
```

Esto reproduce, con una sola herramienta y sin dependencias externas, lo que
antes se obtenía con scripts sueltos: el fundido a negro en el frame 12.000 y
el congelado posterior.

### Límites

- Godot **no** ejecuta el código recompilado ni el motor PS1: no sustituye al
  runtime ni a un emulador.
- El MCP `godot-ai` solo responde con el editor abierto; sin él, las llamadas
  devuelven `PLUGIN_DISCONNECTED`.
- Los MCP de oficina (`deckcraft`, `gridcraft`, `pdfcraft`, `wordcraft`) no se
  usan en este proyecto.
