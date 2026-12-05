# Artefactos locales de HP1 native

> **Nota:** este documento se versiona, pero los artefactos que describe
> (`local/artifacts/`) **no**: son datos derivados de la copia del usuario y
> están excluidos por `.gitignore`. Se conserva el inventario para que un
> colaborador sepa qué evidencia existe en el equipo de trabajo y cómo
> regenerarla.

Este directorio concentra el material de bring-up que antes vivía en
`/tmp/opencode/hp1`. **No se usa `/tmp` para este proyecto**: todo lo que hay
que conservar queda dentro de `hp1-native/local/`.

Migrado el **2026-11-16**. Los logs históricos pueden mencionar rutas
`/tmp/opencode/hp1/...`; son la evidencia de la ejecución original y no se
reescriben.

## Contenido

| Ruta | Qué contiene |
|------|--------------|
| `config/` | `loader.toml`, `combined.toml`, `hle_map.tsv`, `libcd_map.tsv` (copia de la configuración del build). |
| `config/backup/` | Backups de `hp1_recomp4.toml` anteriores a los añadidos manuales. |
| `generated/` | `recompiled.cpp` y `recompiled_fixed.cpp` del último build archivado. |
| `logs/analyzer/` | Salidas de `ps1Analyzer` (loader/overlay, funciones añadidas). |
| `logs/build/` | Salidas de `build_loader.sh`, `ps1Recomp`, CMake y `runtime_build.log`. |
| `logs/runtime/` | Ejecuciones del runtime (arranque, VM, input, OT, VRAM, transiciones). |
| `logs/runtime/reader/` | Cabeza/cola de las trazas del reader del loader (las completas eran 2.7M líneas de espera). |
| `logs/ghidra/` | Volcados y scripts de Ghidra (rangos, refs, handlers). |
| `logs/misc/` | `recomp.log`, `pacing.log` y logs sueltos. |
| `metrics/` | JSON de `PS1_METRICS` (GP0, OT, frames, HLE, SPU). |
| `captures/vram/` | Volcados `PS1_VRAM_DUMP_PATH` (PPM 1024×512). |
| `captures/shots/` | Capturas `PS1_SHOT_EVERY` de la primera tanda. |
| `captures/shots2/` | Capturas de la tanda de transición de escena. |
| `captures/shots_debug/` | Capturas con `HP1_DEBUG_SCREEN_FILL`: el rect 64×64 confirma que el display funciona. |
| `captures/shots_texfill*/` | Evidencia negativa del intento de rellenar páginas de textura desde el VBlank. |
| `captures/shots_loader/` | Capturas del loader durante el bring-up del `LoadImage` HLE (la fuente se llenó después con `hp1_loader_read`). |
| `captures/visible/` | Primer frame visible (pantalla legal/loading) en `shots_visible/`. |
| `captures/textures/` | Título con texturas (logo, nubes, menú) y recortes de las páginas de VRAM. |
| `captures/title/` | Título y menú principal en el build final. |
| `captures/language/` | Selector de idioma (ES/IT/PT) y retorno al menú tras Cross. |
| `captures/gameplay/` | Escena 3D de la pantalla de carga (sala/emblema) tras "Empezar partida". |
| `captures/loading/` | Pantallas `LOAD*.IMG` (nubes/Hedwig, sala) y transición negra durante la carga de WAD. |
| `logs/runtime/textures/` | Logs del fix de texturas, del menú, del puente de pad y `ram700.bin`. |
| `notes/` | Scripts auxiliares (`*_block.py`) y volcados de texto (`dumpb2.txt`, `vm_block.txt`). |

## Build vivo

El build que se ejecuta a diario ya no escribe aquí: usa

```
local/ps1recomp/build/
```

Ese directorio contiene la configuración, el C++ generado y los logs de la
última ejecución de `local/ps1recomp/build_loader.sh`. `local/artifacts/` es
el archivo histórico.

## Límites

- `captures/` y `generated/` son **artefactos locales derivados de la copia
  del usuario**. No se distribuyen ni se consideran parte del código fuente.
- Los recursos originales del juego siguen en `local/extracted/`, también
  fuera de cualquier publicación.
- Las funciones añadidas a mano al TOML (`0x54BC4`, `0x54C54`, `0x30A70`,
  `0x30A28`, `0x30A8C`) son un parche de bring-up; la lista persistente es
  `local/ps1recomp/hp1_recomp4.toml`.

## Estado resumido

- VM desbloqueada por `detectOverlayJumpTable` (176 destinos en `0x3C8F4`).
- Motor y OT activos: 238 `0x3C` + 76 `0x64` + 6 `0x34` en `call#500`.
- El display/rasterizado funciona: `HP1_DEBUG_SCREEN_FILL` pinta un rect
  64×64 que aparece en `captures/shots_debug/`.
- El relleno de texturas desde el VBlank no fue concluyente; la inyección
  GP0 debe hacerse en el hilo del juego.
- `LoadImage` del loader es HLE (2 llamadas, 2 `GP0 0xA0`, 123k palabras) y
  el reader `func_001007E0` es HLE `hp1_loader_read`, que copia `LEGAL.IMG`
  (245.760 bytes) a `0x129890`; la pantalla legal/loading se ve.
- Texturas del overlay: el uploader recortaba contra `info.w/h`
  (`0x6FB58/0x6FB5A`), que `ResetGraph` hleado dejaba a 0. Con
  `gpu_info_addr = 0x6FB56` (1024×512) se emiten 449+ `GP0 0xA0` y el
  título (logo, nubes, menú) se dibuja.
- Pad: tablas BIOS movidas a ROM (`0x1FC40000`) para que la pila no las
  borre; `PadGetState`/`PadState` HLE (7) y `HP1_PAD_BRIDGE=1` inyectan los
  botones. El mensaje "Controlador no encontrado" desaparece y el menú
  responde.
- VSync: se alterna el bit 31 de GPUSTAT por VBlank y se refleja la tabla
  de `InterruptCallback` del overlay (`0x6EA60`) en el runtime; el bucle
  `0x5B714` usa `<< 20`. Cero `VSync: timeout`.
- Memory card: se entrega también `F0000009` (SwCARD), el evento que el
  juego espera.
- Resultado: título → idioma → menú → "Empezar partida" → carga del WAD del
  nivel → prólogo (Hedwig sobre nubes, animado). La escena 3D con HUD
  **todavía no se alcanza**.

## Bring-up del CD y del lector del overlay (2026-11-16, segunda tanda)

- `captures/loading/` (`shot_member_guard*.ppm`) y
  `logs/runtime/loading_member_guard.log` conservan el experimento del corte
  por miembro, que atascaba el loader.
- `HP1_TRACE_OPEN_STAGE`, `HP1_TRACE_OVERLAYREAD`, `HP1_TRACE_FILL`,
  `HP1_TRACE_WAD` (con `[WAD] return`) y `HP1_TRACE_STATE` son las trazas
  nuevas del runtime.
- Causas raíz corregidas en `local/vendor/ps1-recomp`:
  1. `drainPendingCallbacksSlow` solo alimentaba el CD con
     `cdRemaining != 0` y **paraba la unidad** en el streaming de libcd.
  2. Sin *backpressure*, el *pump* continuo leía el disco entero
     (LBA 260.518 en 25 s). Ahora el relleno no consume con el anillo lleno y
     el *pump* no hace ACK de un sector no consumido.
  3. Un sector por *drain* llenaba el anillo de 16 durante la copia de un
     solo sector: el lector lo reiniciaba y releía cada sector **16 veces**.
     Ahora el avance lo marca el *tick* de VBlank.
- Con eso los miembros pequeños se leen exactos (`ENGLISH.BIN` 8988 B,
  `SPANISH.BIN` 10118 B, `FESOUND.WAD`, `FETHUND.WAD`, `REFLECT.DAT`) y el
  WAD `T1I0M000` se parsea hasta su bloque `END ` (388.624 B de cabecera);
  `0x17754` devuelve un puntero válido.
- `HP1_OVERLAY_READ_HLE=1` sirve el lector desde `POTTER.DAT` sin CD; sirve
  para verificar datos, pero el juego acaba igual en el prólogo.
- `PS1_TURBO>1` genera comandos GP0 inválidos (35k en 5 min) y VRAM
  corrupta: es un artefacto, no sirve para diagnóstico.
