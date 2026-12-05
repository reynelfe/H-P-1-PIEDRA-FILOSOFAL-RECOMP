# DuckStation como referencia observable (2026-12-02)

Objetivo: usar el emulador como **oráculo** del juego original, no solo como
captura visual. El entorno queda instrumentado para leer CPU/RAM en vivo,
seguir el arranque y comparar con el recomp.

## Configuración

Fichero: `~/.local/share/duckstation/settings.ini`. Backup del original en
`local/ps1recomp/build/dbg/duckstation/settings.ini.orig`.

Cambios aplicados:

- `[Debug] EnableGDBServer = true`, `GDBServerPort = 2345`.
- `[Logging] LogToFile = true`, `LogToWindow = true`, `LogLevel = Debug`.
- `[Main] ShowDebugMenu = true`.
- `[Pad1] Type = DigitalController` (el menú de idioma no reaccionaba con
  `AnalogController`).
- `[MemoryCards] Card1Type = None` para reproducir el camino «sin tarjeta».
  La tarjeta por juego que creó DuckStation está en
  `local/ps1recomp/build/dbg/duckstation/card_backup.mcd`.

## Arranque

```bash
cd hp1-native
setsid ~/.local/bin/DuckStation-x64.AppImage -earlyconsole \
  "../Harry Potter and the Philosopher's Stone (Europe) (Es,It,Pt).cue" \
  > local/ps1recomp/build/dbg/duckstation/console.log 2>&1 < /dev/null &
```

El log de depuración (CD-ROM, DMA, etc.) sale por `console.log`; el juego se
ve en la ventana de DuckStation.

## Foco e input (Wayland/Umbriel)

`wtype` solo escribe en la superficie con foco. Para enfocar la ventana del
juego:

```bash
wlrctl toplevel list
wlrctl toplevel focus "title:Harry Potter and the Philosopher's Stone"
```

`wlrctl` se compiló en `local/tools/wlrctl/` (binario en `~/.local/bin`).
Teclas de DuckStation: `Enter` = Start, `K` = Cross, `I` = Triangle (cerrar
el menú de pausa), `L` = Circle, `J` = Square, flechas = D-pad.

Secuencia del arranque real observada:

1. Logo PS/SCEE -> selección de idioma (cross = `K`).
2. Menú principal: «Empezar partida» / «Opciones» (cross = `K`).
3. «Empezar partida» -> libro/cutscene de los Dursley -> carga de Hogwarts
   (`T1L1M007`) -> primera escena jugable en Hogwarts.
4. El menú de pausa de DuckStation se cierra con triángulo (`I`).

Nota: el tutorial de Flipendo con Nick (`T1L1M000`) es el **demo/attract**,
no el inicio de partida.

## GDB: CPU/RAM en vivo

El stub GDB de DuckStation escucha en `127.0.0.1:2345`. `gdb` de Arch soporta
MIPS (`--enable-targets=all`). Ejemplo de snapshot:

```bash
timeout 6 gdb -q -batch \
  -ex "set architecture mips:3000" \
  -ex "target remote :2345" \
  -ex "x/8xb 0x800823d9" \
  -ex "x/8i \$pc"
```

Notas:

- La conexión pausa la emulación; `continue` la reanuda.
- `detach` no está soportado por el stub. Al salir de GDB el emulador sigue
  corriendo.
- Direcciones KSEG0: `0x80000000 + dirección física`.

## Descriptor de inicio (PAL)

El estado 3 lee el descriptor en `0x81158 + 0x1281 = 0x823D9`:

```
DuckStation, partida nueva: 0x823D9 = 01 01 00 07
  -> nivel 1, mapa 7 = T1L1M007 (Hogwarts; primera escena jugable)
```

El tutorial de Flipendo con Nick es el demo/attract (`01 00 00 03`,
`T1L1M000`); no es el inicio de partida.

El recomp cargaba `T1L1M008` (sala de los caracoles) porque el skip del aviso
de tarjeta no fijaba el descriptor y el estado 3 usaba el que dejó el
demo/attract. `main_host.cpp` escribe `01 01 00 07` al interceptar el aviso
para `saved=3` (`[NEW-GAME-DESC]`, opt-in `HP1_NEW_GAME_DESC=1`).

## Comparación con el recomp

- Captura del original: `local/ps1recomp/build/dbg/duckstation/focused1.png`
  (cama de Harry) y las capturas del libro/Hogwarts del usuario.
- Captura del recomp con el descriptor corregido:
  `local/ps1recomp/build/dbg/desc007/` (ver `run.out` y capturas).
- El log del recomp debe abrir `T1L1M007.WAD`; si abre `T1L1M008.WAD`, el
  descriptor volvió a ser el del demo.
