# GOAL — Port nativo de HP1 (PS1)

Objetivo: llevar el PoC de "el overlay arranca" a **primer frame visible** y
dejar el camino documentado y reproducible. El trabajo se ejecuta en orden; un
hito no se da por cerrado sin evidencia en la traza.

## Hitos

### G1 — El parser del WAD avanza (XSPT → END)

El anillo del overlay debe recibir datos. Criterio:

- `HP1_TRACE_CHUNK` muestra `magic=0x54505358` (`XSPT`) en el primer chunk.
- El parser avanza por los chunks y llega al terminador `END ` (offset
  `0x9560` del miembro).
- No aparece `Wad error` ni el halt.

Enfoque: copiar el sector en el **read callback del overlay** (`0x10950`) con
`takeSectorPayload`, no en `CdControlB` (ya probado y descartado: rompe el
arranque).

### G2 — Carga inicial completa

Tras el WAD, el juego debe seguir pidiendo recursos (imágenes/niveles) y
completar el arranque sin halts. Criterio: nuevos `[OPEN]` después de
`T1I0M001.WAD` y ningún `while(1)` de error.

### G3 — Primer frame con geometría

El GPU debe recibir primitivas (polígonos/sprites), no solo `FillRect`
negros. Criterio: `VRAM-DUMP` con píxeles no negros.

### G4 — Primer frame visible de juego

La imagen volcada debe corresponder a una pantalla del juego (logo/menú).
Criterio: dump con contenido reconocible y estable durante varios frames.

### G5 — Input

El pad debe llegar al juego (menú navegable). Criterio: una pulsación
scriptada (`PS1_INPUT_SCRIPT`) cambia el estado del juego.

### G6 — Documentación y verificación

Cada hito se documenta en `docs/architecture/ps1recomp-poc.md`; al cerrar,
`cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` y
`py_compile` en verde.

## Estado

- **G1 ✅** — el parser ve `XSPT` (0x54505358) y recorre 7 chunks hasta
  `END ` (0x454E4420). El anillo se llena con `hp1_cd_fill_ring` desde el read
  callback del overlay (`0x10950`), activado con `HP1_RING_FILL=1`.
- **G2 ✅** — tras `T1I0M001.WAD` carga `SKY.IMG`, `FORKLIGT.IMG`, `FLAG1.IMG`
  sin halts; el motor (`FUN_00035CD4` / VM `FUN_00036EC8`) corre a ~45 fps.
- **G3 ✅** — primer frame con geometría y texturas: la escena 3D del nivel
  se dibuja (sala con ventana, emblema y HUD) con las páginas de textura
  cargadas. Histórico: la OT de la intro tenía 1028 nodos, 1024 vacíos y solo
  4 con *draw envs* (`0xE3`, `0xE5`), sin polígonos: el motor no emitía
  geometría en esa pantalla (no era un fallo del GPU).
- **G3 causa raíz (tablas de salto)** — el frame del motor no completaba
  porque la VM perdía su tabla de handlers: `FUN_0003C8F4` despacha por una
  tabla de **176 destinos** (`0x766F4`, índice = argumento), pero el
  recompilador solo recuperó **37** etiquetas internas en la ruta de overlays.
  El destino `0x58` caía en el fallback `JUMP_INDIRECT`, que retorna sin
  restaurar `r17`; la VM quedaba con `r17` apuntando a su propio contexto y
  todos los opcodes siguientes leían palabras del script como handlers.
  Arreglado con `detectOverlayJumpTable` en `ps1Recomp/src/main.cpp` (lee las
  entradas sin relocalizar del imagen del overlay y las marca como labels).
  La función `0x3C8F4` genera ahora una `switch table (176 entries)`.
- **G3 estado actual** — la VM recorre sus 8 casos por frame; el frame del
  motor `FUN_00035CD4` corre **1200+ veces en 15 s** y el modo estricto (sin
  `PS1_DISPATCH_PERMISSIVE`) ya no aborta. El decodificador STR/MDEC necesitó
  añadir a mano `0x54BC4`, `0x54C54`, `0x30A70`, `0x30A28` y `0x30A8C` al
  TOML; con ellos la intro deja de bloquear.
- **G3 escena activa (workarounds)** — con `HP1_MOVIE_ZERO_LBA=241521`,
  `HP1_TICK_TIMER` y `HP1_PAD_BRIDGE`, la intro termina, el timer `0x78A9C`
  avanza (`0x100`, `0x200`, ...) y el input provoca una transición: la lista
  de entidades pasa de `0xD5168` a `0xDC1E8/0xDC07C`. La OT en `call#500`
  tiene **238 `0x3C` + 76 `0x64` + 6 `0x34`** y 81 draw modes; el GPU
  procesa millones de comandos.
- **G3 texturas (causa raíz y fix)** — el display funcionaba, pero las
  páginas `0xE1` (704/768/832/896/960 en y=0/256) y los CLUTs estaban a
  cero. El uploader real del overlay es `0x5A2B0` (equivalente a
  `LoadImage`): escribe `GP0 0xA0` directamente y **recorta w/h contra el
  bloque `info` de libgpu** (`0x6FB56 version`, `0x6FB58 w`, `0x6FB5A h`).
  Como `ResetGraph` está hleado, `info.w/h` valían 0 y **toda** subida se
  reducía a 0×0. Se añade `[timing] gpu_info_addr = "0x6FB56"` al runtime:
  `hle_ResetGraph` inicializa `version=0, w=1024, h=512`. Resultado:
  **449 `GP0 0xA0`** (antes 2), 449 transferencias CPU→VRAM y el título se
  dibuja con logo, nubes y menú. `FUN_00023450` sigue siendo el despachador
  de la cola de assets (`gp+1308`), no el uploader.
- **G3 BIOS tables vs. pila del juego** — el juego usa `sp=0x801FFFF0`
  (el valor de 8 MB del loader se decodifica con 21 bits de dirección), que
  crece justo sobre las tablas A0/B0/C0 que el runtime colocaba al final de
  RAM (`0x1FFB00..0x200000`). La pila borraba la tabla B0 y con ella
  `GetB0Table()`/`InitPAD`/`StartPAD`. Las tablas se mueven a **ROM BIOS**
  (`0x1FC40000`) como en hardware real; `K0/K1` apuntan allí.
- **G3 pad ("Controlador no encontrado")** — el frontend solo marca el
  puerto como conectado cuando su `PadGetState` (`0x5D3CC`) devuelve != 0 y
  su `PadState` (`0x5D2CC`) devuelve **7**; el driver escribe `~botones` en
  `[gp+6060]` (0x78D48) leyendo los botones activo-alto de `0x78CDC+6`.
  El state machine de libpad va por timer/SIO y no corre en este runtime,
  así que ambas funciones devolvían 0 y el juego mostraba su pantalla de
  "Controlador no encontrado en el puerto 1". Se resuelven por HLE
  (`hp1_pad_state`/`hp1_pad_state2` → 7) y `main_host` inyecta los botones
  del host en `0x78CE2`/`0x78D16` con `HP1_PAD_BRIDGE=1`. El mensaje
  desaparece; el juego avanza al **selector de idioma** (banderas ES/IT/PT),
  Cross selecciona y vuelve al **menú principal** (Empezar partida /
  Opciones), que responde a Start/Cross.
- **G4 ✅** — primer frame visible de juego: título, selector de idioma,
  menú principal y prólogo animado (Hedwig volando sobre las nubes), con
  contenido reconocible y estable durante miles de frames.
- **G5 ✅** — input: el pad navega el menú, selecciona idioma y dispara
  "Empezar partida" (la carga del WAD arranca).
- **Pendiente (fuera de G4/G5)** — la **escena 3D jugable** todavía no se
  alcanza: tras cargar el WAD el juego encadena pantallas y acaba en una
  imagen corrupta. Detalle y causas en "Carga del nivel", abajo.
- **G3 cierre: sincronización y tarjeta** — faltaban tres piezas:
  - El wrapper de VSync del juego (`0x5B59C`) espera a que cambie el bit 31
    de GPUSTAT (campo/interlace); `gpu.toggleField()` lo alterna por VBlank.
  - El contador de frames del juego (`[0x70A38]`) lo incrementa el handler
    `0x62C58`, registrado con la `InterruptCallback` estática del overlay
    (`0x58894`). El runtime no veía esa tabla; se refleja `[0x6EA60]` en
    `psyq_state().intrCallback[0]` cada VBlank.
  - El bucle de espera cuenta iteraciones, no tiempo: `0x5B714` usaba
    `<< 15` y agotaba el presupuesto antes de 16,6 ms. El post-proceso lo
    sube a `<< 20` (documentado como workaround de timing).
  - La memory card: `cardRequest` entregaba `F4000001`/`F0000011` pero no
    `F0000009` (SwCARD), que es el evento que el juego abre y espera; sin él
    se quedaba en `waitEvent`.
- **Pantallas de carga** — la sala con el emblema es una de las 28
  `LOAD*.IMG`, no un menú de tarjeta. La memory card se inicializa
  (`InitCARD`/`StartCARD`) pero no se accede (0 lecturas, 0 SIO).
- **Carga del nivel (2026-11-16)** — tres bugs del runtime impedían que el
  CD alimentara el *streaming* de libcd del overlay:
  1. El *pump* de `drainPendingCallbacksSlow` solo avanzaba con
     `psyq_state().cdRemaining != 0` (lecturas del HLE de `CdRead`) y
     **paraba la unidad** en el streaming con `CdControlB(6)`. Ahora avanza
     mientras el controlador siga en `ReadingData` y la lectura no venga de
     `CdRead` (`CdromController::hleMetered()`).
  2. Sin *backpressure* el *pump* leía el disco entero (2,6 M de INT1, LBA
     260.518 en 25 s). Ahora el relleno del anillo no consume con el anillo
     lleno y el *pump* no hace ACK de un sector que nadie consumió.
  3. Avanzar un sector por *drain* llenaba el anillo de 16 durante la copia
     de **un** sector (el lector tiene 2048 *yields* por sector); el lector
     lo reiniciaba y cada sector se releía **16 veces**. Ahora el avance lo
     marca el *tick* de VBlank (ritmo real de la unidad).
  Con esto `ENGLISH.BIN` (8988 B), `SPANISH.BIN` (10.118 B), `FESOUND.WAD`,
  `FETHUND.WAD` y `REFLECT.DAT` se leen exactos, el WAD se parsea hasta su
  bloque `END ` y `0x17754` devuelve un puntero válido.
- **Carga del nivel: lo que falta** — tras el WAD el juego carga imágenes
  (`FORKLIGT.IMG`, `PLAYGAME.IMG`, `PLAYQUID.IMG`, `SP_TEXT.IMG`) y entra en
  el **estado 6** (prólogo en motor): Hedwig sobre nubes, animado y correcto
  (verificado en los dos búferes de display). Sobre el frame 12.000 la
  pantalla funde a **negro** y el juego se queda ahí con estado 6 y **cero
  E/S** (ni `open`, ni CD, ni ISO, ni MDEC): espera un evento/contador
  interno que no llega. Candidatos: fin de audio SPU/CD-XA o un contador
  ligado a VSync/IRQ del prólogo.
- **Corrupción intermitente del estado** — el pool de primitivas del overlay
  (`0x11D4C` ← `0x12660` ← `0x27780`) escribe sobre `0x7759C` en algunas
  ejecuciones (frames ~10.200–11.760) y machaca el estado principal; luego
  el juego despacha basura (`[DISPATCH] Unknown target`). Con
  `HP1_STATE_GUARD=1` una ejecución llegó a 15.420 frames sin corromperse.
  `PS1_TURBO>1` produce comandos GP0 inválidos (artefacto).
- **Máquina de estados PAL (verificada 2026-11-19)** — el `RESEARCH.md` de
  referencia da las direcciones del build USA; en EURO2 (PAL) el mapa es:
  - `0x7759C` = estado activo, `0x775A4` = estado guardado, `0x775AC` =
    marca de tiempo del último cambio de estado (snapshot de `0x78AB8`).
  - Tablas de despacho (15 entradas, 0x3C de separación): **paso**
    `0x6AF3C`, **entrada** `0x6AF78`, **por frame** `0x6AFB4`.
  - Bucle principal del overlay `0x10000`: `0x101B8` ejecuta
    `0x10710` (pad + efecto de transición + VSync), luego `table3[estado]`
    (por frame) y luego `table1[estado]` (paso, devuelve 1 = cambio de
    estado). El bucle interno repite hasta que el paso devuelve 1; la
    entrada `table2[estado]` corre una vez por cambio.
  - Estado 6 (transición): entrada `0x26868` (arranca efecto modo 2),
    por frame `0x27780` (`0x2702C` + `0x12660` + `0x318BC`), paso `0x25108`.
  - Efecto de transición: puntero en `0x78984`, "terminado" en `0x78188`,
    progreso `0x7818C`, paso `0x78190`; actualizador `0x2A284` (llamado
    desde `0x10710`) despacha el callback (`0x2A234` para modo 2, que al
    terminar llama a `0x28744`: pone `done=1` y **borra `0x78984`**).
  - UI/pantallas: id en `0x7C7A8`, flag de carga en `0x7842C`, manejador
    por frame `0x318BC` (35 pantallas) y `0x24D38` para la rama sin efecto.
- **Bloqueo del prólogo (causa raíz verificada)** — el paso del estado 6
  (`0x25108`) sólo aplica el estado guardado si `[0x78984] != 0` **y**
  `[0x78188] != 0`. El actualizador corre antes (bucle `0x101B8`:
  `0x10710` → `table3` → `table1`) y `0x2A234` borra el puntero al
  completar, así que la condición nunca se ve. Volcado de RAM en frame
  12500: `state=6 saved=3 callback=0 done=1 progress=-81 screen=0`;
  `0x78AB8` (reloj de nivel) congelado en 1398 desde la entrada al estado
  6. La pantalla funde a negro entre los frames 10.000 y 12.000 (los dos
  búferes de display a cero) y el motor sigue corriendo (`[ENGINE]`
  19.800+ frames) sin cambiar de estado.
- **Prueba diferencial** — `HP1_FORCE_TRANSITION=1` aplica una sola vez
  `0x7759C = 0x775A4` cuando se detecta esa condición. Resultado: el juego
  sale a **estado 3**, carga `LOAD14.IMG` y `T1L1M008.WAD` (primer nivel
  real) y encadena la carga. Es un diagnóstico opt-in (por defecto
  desactivado): fuerza la transición también en fundidos que el juego
  quiere que NO cambien de estado (el fundido inicial del prólogo), así
  que no es un fix.
- **Siguiente bloqueo** — ya dentro del nivel, la VM de Strategy
  (`0x36EC8`) despacha a destinos que son **etiquetas interiores** de
  funciones ya recompiladas (`0x4303C` dentro de `0x42FF0`, `0x5E814`
  dentro de `0x5E7D4`, `0x60050` dentro de `0x5FDFC`), y
  `recomp_dispatch` sólo resuelve inicios de función → `[DISPATCH]
  Unknown target`. Falta que el despacho acepte destinos interiores
  (mismo tipo de arreglo que la tabla de 176 entradas de `0x3C8F4`).
  Después, interacción (cámara/HUD) y audio.
- **Fix del recompilador: tablas de punteros (2026-11-19)** — `0x318BC`
  (gestor de pantallas) despacha por una tabla de 35 punteros en `0x76390`;
  sus entradas son etiquetas **interiores** de la propia función
  (`0x319DC` para la pantalla 0). `detectOverlayJumpTable` no la detectaba
  porque `traceToLui` se quedaba con el primer `lui` del operando `rs`
  (el que carga el id de pantalla en `0x319A8`) en vez del que construye la
  tabla (`0x319BC`), produciendo una dirección fuera de la imagen. Ahora
  prueba ambos operandos del `addu` y valida que la tabla caiga dentro del
  overlay; la tabla se emite como `switch table (30 entradas)` y
  `0x319DC` como etiqueta. Resultado: **cero `[DISPATCH] Unknown target`**
  en la ejecución (antes 5+ por frame) y la pantalla 0 vuelve a ejecutar su
  handler (`0x31228`). Archivos: `ps1Recomp/src/main.cpp`.
- **La pantalla del bloqueo (verificada con captura)** — entre los frames
  1.500 y 7.500 el juego muestra la escena del prólogo (nubes y Hedwig)
  con el rótulo **«Comprobando TARJETA DE MEMORIA»** y la imagen queda
  congelada (frames idénticos). La secuencia de tarjeta sí se completa:
  `_card_info` (cambiada) ×2 → `_card_write` sector `0x3F` → `_card_info`
  (presente), con los eventos SwCARD/HwCARD entregados. No hay reintentos
  ni SIO pendiente. Es decir: la tarjeta responde, pero el juego se queda
  en esa pantalla.
- **Hipótesis siguientes (por orden)**:
  1. La transición de fin de prólogo se pierde por la carrera del efecto
     (ver arriba) y la pantalla de tarjeta es el último frame dibujado.
     `HP1_FORCE_TRANSITION=1` lo salta y llega a cargar `T1L1M008.WAD`.
  2. El chequeo de tarjeta espera un estado concreto de `_card_status` /
     directorio que el HLE no reproduce (la tarjeta emulada está a ceros).
     Probar con una tarjeta formateada (marcas `0xA0`/`0xFF`) para
     descartarlo.
- **La pantalla de tarjeta es el visual de la transición (2026-11-19)** —
  con `HP1_FORCE_TRANSITION=9000` no se disparó a ese frame: en ese momento
  `[0x78984] != 0`, es decir, había un **efecto de transición activo**
  (el rótulo se dibuja *durante* el efecto). En el volcado del frame 12.500
  el efecto ya había terminado (`callback=0`, `done=1`) y el estado seguía
  en 6: es la misma carrera, aplicada al fundido de fin de prólogo. El
  arreglo correcto es enganchar la finalización del efecto (callback
  non-zero → 0 con `done=1`) y aplicar el estado guardado una sola vez;
  el problema es distinguir ese fundido del fundido de *entrada* al prólogo
  (mismo patrón), por lo que hace falta una condición adicional del juego
  antes de convertirlo en fix.
- **Causa raíz revisada: el efecto no se ejecuta (2026-11-19, `HP1_TRACE_EFFECT`)** —
  traza cada 60 frames de `[0x78984]`/`[0x78188]`/`[0x7818C]`: desde el frame
  1.440 hasta el 13.920 el callback queda en `0x2A234`, `done=0` y el progreso
  **congelado en `0xFFFFFFEF` (-17)**. Una sola llamada lo completaría
  (`-17-32 = -49`, y `-64 < -49` no se cumple → `0x28744`). Es decir: **el
  actualizador `0x2A284` no se vuelve a llamar**. No es la carrera del paso;
  el juego se queda antes del bucle interno (`0x101B8`), en la puerta
  `0x26088` del bucle externo, cuya pila de stall es
  `0x10000 → 0x1150C → 0x5B59C → 0x5B714` (espera de VSync con `timeout`).
  El siguiente dato es el contador que espera esa puerta (`[0x6FCD0]`,
  `[0x6FCD4]`, `[0x6FCDC]`) frente a `[0x70A38]`.
- **Medido (2026-11-19)**: `[0x6FCD0]=0x1F801814` (GPUSTAT) y
  `[0x6FCD4]=0x1F801110` (Timer1, hblank retrace) son los punteros que lee el
  wrapper `0x5B59C`; `[0x6FCDC]` (base del VSync) vale `0x57F` al entrar al
  estado 6 y **queda congelado** mientras `[0x70A38]` sigue avanzando
  (`0x58B`, `0x5C7`, `0x603`, ...). Es decir, la puerta espera un cambio de
  **Timer1/GPUSTAT** que su lectura a través del runtime no produce, y por eso
  `0x10710` (y con él el efecto y el motor) no vuelve a ejecutarse. Siguiente:
  revisar el tick/lectura de Timer1 en modo hblank y el bit 31 de GPUSTAT en
  esa ruta.
- **Fix aplicado: `Memory::read32` no mapeaba los timers** — el wrapper de
  VSync lee `0x1F801110` con `lw` (32 bits), y `read32` sólo tenía ramas para
  GPU/MDEC; la lectura caía en «I/O → 0». El objeto `Timers` sí estaba vivo
  (lectura directa `timers.readRegister(0x1F801110)` = `0xC44B`, `0xC552`, ...
  +263/frame), pero el guest veía 0 y la espera de frame nunca avanzaba.
  Añadida la rama `0x1F801100..0x1F801130` en `read32`
  (`ps1Runtime/include/runtime/memory.h`). Verificado en ejecución:
  `memory.read32(0x1F801110)` devuelve el mismo valor que la lectura directa.
- **G3 LoadImage del loader (HLE)** — `func_00102E44` es el `LoadImage` de
  PsyQ del loader. El loader está enlazado con pila de **8 MB**
  (`[0x10C7B0]=0x800000`); `__start` dejaba `sp=0x807FFFF0`, fuera de los
  2 MB, y el RECT de `LoadImage` se corrompía. Se fija
  `[0x10C7B0]=0x200000` y se sustituye `0x00102E44` por HLE
  `libgpu_LoadImage` en `build_loader.sh`. Resultado:
  `hle.libgpu_LoadImage` 2, `GP0 0xA0` 2 y **123.072 palabras** al GPU
  (antes 218). La fuente `0x129890` del loader está a cero: la pantalla de
  carga no se llena. La traza `[READER]` muestra
  `size=245760 d8a0=945 d8b4=0 d8c8=0`: el loader espera su propio anillo
  de CD, pero `HP1_RING_FILL` solo llena el del overlay (`0x1F0000`).
  Siguiente: llenar el anillo del loader o HLE del reader `func_001007E0`
  (`LEGAL.IMG`, LBA 945, 245760 bytes); después, el caso de textura del
  overlay (`FUN_00023450`).
- **Persistencia** — el build vivo está en `local/ps1recomp/build/` y el
  archivo histórico en `local/artifacts/` (config, generado, logs, métricas,
  capturas y notas). No se usa `/tmp/opencode` para este proyecto. Detalle en
  [`docs/session-notes/artifacts-inventory.md`](docs/session-notes/artifacts-inventory.md).
- Reproducción base:
  ```bash
  HP1_SKIP_CDINIT=1 HP1_PRELOAD_OVERLAY_DIR=1 HP1_FORCE_AUDIO_CONSUME=1 \
  PS1_DISPATCH_PERMISSIVE=1 \
    ./build/ps1Runtime/ps1Runtime --config .../hp1_runtime_loader.toml
  ```
- Reproducción con workarounds de escena:
  ```bash
  HP1_SKIP_CDINIT=1 HP1_PRELOAD_OVERLAY_DIR=1 HP1_FORCE_AUDIO_CONSUME=1 \
  HP1_RING_FILL=1 HP1_MOVIE_ZERO_LBA=241521 HP1_TICK_TIMER=1 \
  HP1_PAD_BRIDGE=1 PS1_INPUT_SCRIPT="800:start,1400:cross" \
  PS1_DISPATCH_PERMISSIVE=1 \
    ./build/ps1Runtime/ps1Runtime --config .../hp1_runtime_loader.toml
  ```

## Enfoque con herramientas nuevas (2026-11-22)

Se instaló el MCP **`godot-ai`** (47 herramientas) sobre un proyecto Godot 4.7
propio, `../hp1-godot/`, para dejar de depender de capturas manuales y de
scripts sueltos al diagnosticar el frame. El runtime recompilado **no** se toca
desde Godot: Godot es la capa de inspección y de prototipado visual.

### Qué aporta al objetivo

| Herramienta | Uso en este proyecto |
|---|---|
| `godot --headless -s tools/vram_report.gd` | Informe determinista de los volcados `PS1_VRAM_DUMP_PATH` / `PS1_SHOT_EVERY`: % de píxeles no negros, luminancia media y diferencia con el frame anterior, por cada página de display. Sustituye los análisis ad-hoc con ImageMagick/Python. |
| Escena `frame inspector` (pendiente) | Ver los dos búferes y el filmstrip de forma interactiva, con recorte al área de display y diff entre frames. |
| `godot-ai` (`scene_manage`, `node_create`, `script_patch`, `editor_state`) | Crear y editar esas escenas/herramientas desde el agente sin escribir a mano todo el `.tscn`. |
| `project_run` / `logs_read` | Ejecutar el inspector y leer su salida sin salir del editor. |

### Por qué ayuda con el bloqueo actual

El atasco del prólogo se ha diagnosticado con estadísticas de imagen
(`nonblack`, `diff`) y trazas del guest. El informe de Godot ya reproduce ese
análisis y lo hace repetible:

```
shot_12000.ppm page0 nonblack= 0.0% diff=100.0%   <- fundido a negro
shot_14000.ppm page0 nonblack= 0.0% diff=  0.0%   <- congelado
```

El siguiente paso del inspector es añadir el volcado de RAM junto al frame
(`PS1_RAM_DUMP_FRAME`) para correlacionar `[0x7759C]`, `[0x78984]` y el valor
de retorno del paso `0x2441C` con la imagen que se ve.

### MCPs y skills revisados

- **`godot-ai`**: el único relevante para el port. Requiere el editor abierto
  (servidor MCP del addon); sin editor, las llamadas devuelven
  `PLUGIN_DISCONNECTED`.
- **`deckcraft` / `gridcraft` / `pdfcraft` / `wordcraft`**: apps de oficina,
  sin relación con el recomp; no se usan aquí.
- **Skills**: no existe skill de Godot en la biblioteca (`search_skills
  "godot"` devuelve 0 de 440). Las que aplican al trabajo siguen siendo
  `systematic-debugging`, `verification-before-completion` y
  `subagent-driven-development`.

### Regla de uso

Godot **no** sustituye la evidencia del runtime: la fuente de verdad sigue
siendo `PS1_METRICS`, los volcados de RAM/VRAM y las trazas del guest. Godot
solo los presenta y los compara.

## Lección metodológica: las trazas cambian el punto de parada (2026-11-22)

La instrumentación acumulada (`[CNT]`, `[DISP]`, `[PRESENT]`, `[GATE1]`,
`[INNER]`, `[BR]`, `[RET]`, `[P]`, `[F]`) ha permitido acotar el bloqueo, pero
también ha revelado que **el punto de parada no es reproducible entre
ejecuciones**: el último vsync observado para la misma transición varía según
las trazas activas (948, 1072, 1074, 1332, 1397, 1407, 1419 en distintas
corridas).

Causa: el runtime pacea por VBlank del host y el guest ejecuta un número
variable de iteraciones por frame; cada `fmt::print` añade latencia y desplaza
la iteración en la que el paso escribe el estado. Por eso las mediciones de
vsync no son comparables entre corridas con distinto conjunto de trazas.

Consecuencia práctica: antes de seguir con micro-instrumentación hay que
**fijar el modo de ejecución** (paso determinista o lockstep) o, como mínimo,
usar siempre el mismo conjunto de trazas y comparar sólo dentro de una misma
corrida.

### Estado del bloqueo con la evidencia actual

- La ruta `0x10710 → 0x140F0/0x131CC/0x2A284/0x4C880` se ejecuta completa
  (10 veces) ya con `state=6` (`[F] n=10 vsync=1407`).
- La entrada del estado 6 (`0x26868`) se ejecuta y retorna (`[ENTRY] in/out`),
  e instala el callback `0x2A234` (`[CB-WATCH] vsync=1419`).
- El post-proceso de cambio de estado sólo corre en estado 2 (`[P] ... 1072`).
- Después de la entrada, no hay más iteraciones del bucle interno en esa
  corrida, pero el punto exacto varía con las trazas.

Siguiente paso recomendado: ejecución determinista (mismo conjunto de trazas,
idealmente lockstep) y, con ella, localizar la iteración exacta en la que el
bucle deja de llamar a `0x10710`.

## Modo determinista: driver lockstep (2026-11-22)

Se añadió `tools/ps1step.py`, que usa el modo lockstep del runtime
(`PS1_STEP=<dir>`, FIFOs `obs`/`cmd`) para avanzar el juego exactamente N
VBlanks por comando y consultar memoria con `peek`. Con él las mediciones ya
no dependen del pacing del host ni del coste de las trazas.

### Resultado determinista del bloqueo

```
f=5008  state=6 saved=3 cb=0x2A234 done=0 prog=0x6F step=0x20
f=10672 state=6 saved=3 cb=0x2A234 done=0 prog=0x6F step=0x20
```

- El efecto **sí arranca y avanza** en estado 6: 303 → 271 → … → 111
  (seis pasos de 32).
- A partir de ahí queda congelado en `0x6F` hasta el frame 10.672, con el
  callback instalado y `done=0`.

Es decir: el bucle interno ejecuta unas seis iteraciones con el efecto activo
y después deja de llamar a `0x2A284`. El bloqueo es **reproducible y
determinista**, así que la próxima instrumentación dará un punto fijo.

### Uso

```sh
python3 hp1-native/tools/ps1step.py
```

El script crea los FIFOs en `local/tmp/step`, lanza el runtime con el
entorno de bring-up, aplica la secuencia de entrada (start/cross) con
`step <frames> <botones>` y hace `peek` de `0x7759C`, `0x775A4`, `0x78984`,
`0x78188`, `0x7818C` y `0x78190` cada 300 frames.

### Siguiente paso con esta base

Instrumentar `0x10710` con una marca por iteración y detener el driver justo
en el frame donde el progreso deja de cambiar (6ª actualización), para
identificar la llamada que no retorna con un punto de parada fijo.

### Corrección de instrumentación (2026-11-22)

La marca `[BR]` se inyectó con `replace(..., 1)` sobre un bloque que aparece
**dos veces** en `0x10000` (el retorno de la entrada en `0x10148` y el del paso
en `0x10200`). Se instrumentó el **primero**, no el del paso. Por eso los
valores `ds=0/1` atribuidos al paso correspondían en realidad a la entrada, y
las conclusiones basadas en ellos (salida del bucle en `0x10200`) no son
válidas.

La marca `[L]` en `L_00010198` sí está bien inyectada y **nunca se imprime**:
el flujo no llega a ese label en estado 6.

Datos que siguen en pie (lockstep determinista):

- El efecto avanza hasta `prog=0x6F` **antes** de entrar en estado 6.
- `0x10710` no se ejecuta con `state==6` (`[F]` vacío).
- `state=6`, `saved=3`, `cb=0x2A234`, `done=0` estable hasta el frame 10.672.
- Sin `T1L*.WAD`.

Siguiente instrumentación correcta: inyectar la marca en el **segundo**
bloque (el del paso), usando el `ra 0x00010200` como ancla, y comprobar si el
`goto L_00010198` se ejecuta y por qué el label no se alcanza.

## Tarjeta de memoria: causa del atasco y decisión (2026-11-22)

Con el driver determinista (`tools/ps1step.py`) se comparó la misma corrida
con tarjeta y sin ella:

| Config | `loopB8` (cuerpo del bucle) | Efecto |
|---|---|---|
| tarjeta presente | congelado en **1586** desde vsync 3390 | `prog=0x6F`, `cb=0x2A234` |
| sin tarjeta (`PS1_CARD` ausente) | **creciendo** (13d1→1401→1431→1461) | `prog=0xFFFFFFAF`, `cb=0` (efecto completado) |

Con la tarjeta presente, el juego se queda en la comprobación de memory card
(el rótulo «Comprobando TARJETA DE MEMORIA») y el bucle principal deja de
iterar; sin tarjeta, el bucle sigue y el efecto de transición termina.

### Decisión

- **Sin memory card por defecto**: `main_host` marca ambas tarjetas como
  ausentes salvo que se pase `PS1_CARD=1` (que reactiva el HLE para depurarlo).
- El guardado del port será **un sistema de PC**, no la tarjeta PS1: se
  implementará sobre el bloque de estado del juego (`0x580` bytes en
  `0x82404` según `RESEARCH.md`) más la tupla de localización
  (`0x7B5E8`, `0x7B5DC`, `0x7D338`, `0x7C800`), con un formato propio
  (JSON/binario) y ranuras en disco. La UI podrá vivir en el proyecto Godot.
- El HLE de tarjeta queda intacto y disponible para experimentos, pero no
  forma parte de la ruta por defecto.

### Sistema de guardado de PC: formato con fechas (diseño, 2026-11-22)

Ranuras en disco, independientes de la memory card:

```
saves/
  slot1.hpsave        # JSON + blob binario (o .json + .bin)
  slot1.meta.json     # metadatos legibles para la UI
```

Metadatos (`slot1.meta.json`):

```json
{
  "format": 1,
  "slot": 1,
  "created_at": "2026-11-22T10:15:00-05:00",
  "updated_at": "2026-11-22T12:40:31-05:00",
  "play_time_ms": 3721000,
  "level": { "family": 0, "world": 1, "mission": 8 },
  "checksum": "sha256:..."
}
```

- `created_at` / `updated_at` en ISO-8601 con zona horaria del sistema: es la
  «fecha» que mostrará el menú de guardado (equivalente a la fecha que la PS1
  escribía en la tarjeta).
- `play_time_ms` se acumula desde el arranque y se guarda con el slot.
- `level` es la tupla de localización (`0x7B5E8`, `0x7B5DC`, `0x7D338`,
  `0x7C800`).
- El estado del juego son los `0x580` bytes de `0x82404`, en un blob aparte
  con `checksum` para detectar corrupción.

Carga: validar `format` y `checksum`, restaurar el blob y la tupla, y fijar el
estado de transición adecuado. La UI (lista de ranuras con fecha y tiempo
jugado) puede vivir en el proyecto Godot.

## Nivel cargado pero script corrupto (2026-11-22)

Con `HP1_BOOT_LEVEL=4000` + `HP1_TRANSITION_LATCH=600` el juego entra al
nivel: carga `LOAD14.IMG` y `T1L1M008.WAD`, alcanza `state=4` e imprime su
banner (`Running version Oct 3 2001 11:38:38 [special project]`).

Pero la pantalla de carga no avanza y el log muestra el motivo:

```
Unknown target: 0x44414F4C (RA=0x00036F7C)   -> "LOAD"
Unknown target: 0x4D492E36 (RA=0x00036F7C)   -> "6.IM"
Unknown target: 0x6463206E (RA=0x00036F7C)   -> "n cd"
```

`RA=0x36F7C` es el despacho de opcodes altos de la VM de Strategy
(`0x36EC8`). Los "opcodes" son ASCII de los nombres `LOAD*.IMG`: el puntero de
script del nivel apunta a la **zona de cadenas**, no al bloque de datos del
WAD. El motor carga el nivel pero su script no puede ejecutarse, por eso la
pantalla de carga no termina.

Siguiente medición: leer el puntero de script del actor al entrar en el nivel
y comprobar si cae dentro del bloque `XSPD` de `T1L1M008.WAD`; si no, revisar
la carga del chunk `XSPD` y la relocalización DPSX.

## Tarjeta de memoria: investigación comparativa (2026-11-28)

La captura del aviso «Ninguna TARJETA DE MEMORIA insertada…» corresponde al
camino sin tarjeta (`PS1_CARD` sin definir). Las tarjetas del proyecto existen
y están formateadas (`memcards/card1.mcd`, `card2.mcd`, 128 KiB). Con
`PS1_CARD=1` el juego pasa del aviso a **«Comprobando TARJETA DE MEMORIA»** y
se queda ahí: la tarjeta se detecta, pero la comprobación no termina. El
detalle, la comparación con PS1Recomp/PSXRecomp/Ape Escape/HP1Recomp de
referencia y las opciones están en
[`docs/architecture/memory-card-research.md`](docs/architecture/memory-card-research.md).

Se añadió `[paths] memcard_dir` al TOML para que `PS1_CARD=1` use las tarjetas
del proyecto y no cree otras en el CWD del vendor. Sigue pendiente el fix de
la finalización asíncrona de la tarjeta; no se activa por defecto.

Actualización 2026-12-02: el salto del aviso es independiente de `PS1_CARD`.
Está activo por defecto (también si se arranca con `PS1_CARD=1`, porque la
tarjeta HLE puede acabar devolviendo «sin tarjeta»); el único opt-out es
`HP1_NO_SKIP_CARD=1`. La puerta anterior (`PS1_CARD` ausente) hacía reaparecer
el aviso en las pruebas de tarjeta.

## Plan D aplicado: guardado de PC (2026-11-28)

La tarjeta real queda aparcada: la libcard PAL tiene dos contextos
(`0x88308`/`0x88318`) que se reinician mutuamente y la HLE de PS1Recomp no
reproduce su modelo asíncrono. Se implementó el guardado de PC sobre el bloque
`0x82404..0x82984` + tupla de localización, con checksum SHA-256 y metadatos
ISO-8601.

- Herramienta: `tools/hp1save.py` (`save`, `load`, `info`).
- Formato y uso: `docs/architecture/pc-saves.md`.
- Verificado: con `--force-transition` en el frame 6000 el juego carga el
  nivel (estado 4); `save --slot 2` captura la sala del emblema
  (`sha256=3ade201b…`) y `load --slot 2` restaura el mismo bloque y la misma
  imagen inmediata. A los 120 VBlanks llega el fundido del nivel, no un fallo
  del guardado.
- El siguiente bloqueo sigue siendo el puntero de script del nivel; el
  guardado de PC no lo resuelve.

## Nivel: lector CD y etiquetas interiores (2026-11-28)

Con el aviso de tarjeta ya saltado automáticamente (`[SKIP-CARD]` en el frame
1441, estado 3, y estado 4 al frame 5000), se midió el contenido del XSPD en
RAM:

- Base DPSX `0x7B4E0` = `0xBB80C` (varía por ejecución).
- Los primeros `0x1000` bytes coinciden con `T1L1M008.WAD`; a partir de
  ~`0x50000` el buffer **no coincide** (patrones `0x44/0x77/0x99`).
- Con `HP1_OVERLAY_READ_HLE=1` el XSPD completo coincide con el WAD y la tabla
  de actores contiene scripts válidos (`0x548C4`, `0x541DC`, ... con opcode
  `0xCF`). Es decir: **el puntero de script no era el problema**; el lector
  CD real corrompe/trunca el chunk grande. Desde 2026-12-02 el HLE es el
  camino por defecto; `HP1_NO_OVERLAY_READ_HLE=1` vuelve al lector real.
- Aun con datos válidos quedan despachos a etiquetas interiores
  (`0x4303C` dentro de `0x42FF0`, `0x5E814` dentro de `0x5E7D4`, `0x60050`
  dentro de `0x5FDFC`). Añadirlas como funciones en el TOML **no sirve**:
  aparecen nuevas etiquetas interiores (`0x43410`, ...) y el número de
  `[DISPATCH] Unknown target` crece. Hay que ampliar
  `detectOverlayJumpTable` para detectar esas tablas, no trocear funciones.

Siguiente: corregir el lector CD (o usar el HLE para WADs grandes como
workaround) y extender la detección de tablas de salto del recompilador.

Actualización 2026-12-02: el HLE del lector es ahora el camino por defecto
(`HP1_NO_OVERLAY_READ_HLE=1` vuelve al lector real). Con él, el aviso de
tarjeta se salta solo (`[SKIP-CARD]`, frame 1441) y la sala del nivel se
mantiene visible y estable en los frames 5000–6500. Quedan 74
`[DISPATCH] Unknown target`, casi todos etiquetas interiores
(`0x4303C`, `0x5E814`, `0x60050`, ...); la escena se dibuja pero los scripts
de actores/HUD no avanzan.

Dos intentos de arreglarlo desde el TOML **fallaron y se revirtieron**:

- Añadir `0x4303C`, `0x5E814`, `0x60050` como funciones: aparece una cascada
  de nuevas etiquetas (`0x43410`, ...) y los `Unknown target` suben a 13.382.
- Fusionar `0x42CCC`/`0x42FF0`/`0x43404` en una sola función: el juego deja
  de llegar al nivel (`main=2` en el frame 5000).
- Ampliar solo el tamaño de `0x42CCC` (0x808, sin borrar las funciones
  siguientes): el salto directo `0x42FB4 -> 0x4303C` ya se ejecuta y el nivel
  se carga **una sola vez** (incluye `PLAYGAME.IMG`/`PLAYQUID.IMG`/`SP_TEXT.IMG`),
  pero el fundido pendiente del aviso de tarjeta tiene destino
  `[0x78A94] == 8` y el paso del estado 3 (`0x24794`) devuelve a `main=2`.
  Confirmado con watchpoint en `0x775A4`: escribe 2 desde `0x24794`, no desde
  el cargador. Para aprovechar esta vía hay que fijar también el destino del
  fundido (respuesta «Sí» del aviso) o limpiar `0x78A94` antes de que termine.

La solución correcta es del recompilador: **stubs de reanudación** para
etiquetas interiores (entrar en la función padre con un PC de reanudación) o
detección de vtables/tablas de punteros en los datos, no trocear funciones.
El build actual quedó restaurado al estado que llega a la sala:
`[SKIP-CARD]` en el frame 1442 y `main=4` con la sala visible en el frame 5000
(`local/ps1recomp/build/dbg/skipfix2/shot_05000.png`). El experimento de tamaño
queda guardado en `recompiled_size_fixed.cpp` / `combined_size.toml`, fuera del
runtime.

Actualización 2026-12-02 (tarjeta): el auto-skip ya no depende de `PS1_CARD`;
está activo por defecto y solo se desactiva con `HP1_NO_SKIP_CARD=1`. La puerta
anterior hacía reaparecer el aviso en las pruebas con tarjeta.

## Nivel estable: size override y estado 4 (2026-12-02)

El overlay con `0x42CCC` extendido a `0x808` (sin borrar `0x42FF0`/`0x43404`)
elimina los `Unknown target` y carga `T1L1M008.WAD` una sola vez. Los scripts y
el HUD arrancan: la escena inicial muestra a los personajes y el diálogo
«Unos caracoles se han escapado…».

El estado 4 volvía al menú porque su paso (`0x24A10`) interpreta **cualquier**
efecto terminado como salida, y el fundido de entrada del nivel seguía activo
al entrar en 4. Ahora el runtime limpia `0x78984`/`0x78188` mientras está en
estado 4 (opt-out: `HP1_NO_HOLD_STATE4=1`). El skip del aviso fija el destino 4
cuando el estado guardado es 3.

Verificado con `HP1_SKIP_CARD_NEXT=4 HP1_HOLD_STATE4=1`:
`main=4` estable en los frames 4700–6100 (`local/ps1recomp/build/dbg/hold4/` y
`hold4input/`). El override de tamaño se aplica en `build_loader.sh`, así que
`recompiled_fixed.cpp` se regenera con él.

Pendiente inmediato: la escena inicial queda estática y el cross no avanza el
diálogo. Hay que comprobar si el motor/VM sigue corriendo (reloj `0x78AB8`,
`HP1_TRACE_VM2`) o si la escena espera otro input/evento.

Actualización 2026-12-02 (sin letrero y nivel correcto): el aviso ya no llega a
dibujarse. Se instala un watchpoint de escritura en `0x7759C`: cuando el juego
escribe 6 (entrada del aviso), se redirige en el acto a 3 con `saved=4` y
`0x78A94=0` (`[SKIP-CARD-WRITE]`). El estado 4 limpia el efecto de entrada
(por defecto) para no salir al menú.

Referencia con DuckStation (`docs/architecture/duckstation-tooling.md`): al
elegir «Empezar partida» el original carga la **casa de los Dursley** (la cama
de Harry con la carta de Hogwarts y la rosa), no el tutorial de Flipendo. El
descriptor de inicio PAL es `0x823D9 = 01 01 00 07` (`T1L1M007`). El tutorial
`T1L1M000` (`01 00 00 03`) y la sala `T1L1M008` son demos/attract.
El skip ahora escribe ese descriptor (`[NEW-GAME-DESC]`) cuando `saved=3`,
con `HP1_NEW_GAME_DESC=1` (opt-in; el build por defecto no lo fuerza).

El parche que reducía el timeout del menú de 3001 a 60 se **revirtió**: lanzaba
el demo/attract (M008) antes de que se pudiera seleccionar «Empezar partida».
El menú vuelve a esperar la selección. El forzado directo 3→4
(`HP1_LEVEL_DIRECT=1`) sigue siendo solo diagnóstico: interrumpe la carga real
y congela la pantalla de carga.

## Handoff 2026-12-02

Se cierra la sesión con el descriptor M007 cargado (`T1L1M007.WAD`) pero el
estado 3 atascado en la pantalla de carga: el frame handler del estado 3
(motor/VM) no vuelve, el efecto `0x2A234` queda en `progress=0xEF` y el estado
no pasa a 4. La carga es necesaria (forzar 4 deja la pantalla de carga, no el
hall). Todos los detalles, pruebas, rutas, parches y el siguiente paso (traza
VM del loading screen) están en
[`docs/session-notes/2026-12-02-handoff.md`](docs/session-notes/2026-12-02-handoff.md).


