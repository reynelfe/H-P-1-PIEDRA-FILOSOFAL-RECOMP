# Directivas del proyecto HP1 native

## Archivos de trabajo: todo dentro del proyecto

- **Prohibido** usar `/tmp`, `/tmp/opencode`, `mktemp` o cualquier carpeta
  temporal para scripts, logs, capturas, parches o artefactos.
- Los scripts de diagnóstico van en `local/ps1recomp/scratch/`.
- Las pruebas y capturas van en `local/ps1recomp/build/dbg/<nombre>/`.
- Los guardados van en `saves/`; las tarjetas, en `memcards/`.
- Si una herramienta externa obliga a usar un temporal, redirigir con
  `TMPDIR=<proyecto>/local/tmp`.
- Motivo: las sesiones anteriores perdieron el hilo porque los scripts y
  resultados quedaron en `/tmp/opencode` y no en el proyecto.

## Tarjeta de memoria

- El aviso «Ninguna TARJETA DE MEMORIA… ¿Continuar sin guardar?» se intercepta
  en el mismo write de estado 6, antes de que se dibuje: se redirige a estado
  3 (carga) con destino 4. Traza: `[SKIP-CARD-WRITE]`.
- El menú conserva su espera original (3001 frames). Reducirla a 60 arrancaba
  el demo/attract (`T1L1M008`) antes de que se eligiera «Empezar partida».
- Referencia DuckStation (`docs/architecture/duckstation-tooling.md`): el
  inicio real es la **casa de los Dursley** (cama de Harry con la carta y la
  rosa), `T1L1M007`, descriptor `0x823D9 = 01 01 00 07`. El tutorial de
  Flipendo (`T1L1M000`, `01 00 00 03`) es el demo/attract. El forzado del
  descriptor es opt-in (`HP1_NEW_GAME_DESC=1`); con `01 01 00 07` carga
  `T1L1M007.WAD`, pero el estado 3 se queda en la pantalla de carga (frame
  handler del motor/VM; ver `docs/session-notes/2026-12-02-handoff.md`).
- El estado 4 limpia el efecto de entrada para que su finalización no se
  interprete como salida al menú (`HP1_NO_HOLD_STATE4=1` lo desactiva).
- Todo lo anterior está activo **por defecto**, también con `PS1_CARD=1`.
  Único opt-out global: `HP1_NO_SKIP_CARD=1` (vuelve al aviso y a la ruta
  normal de tarjeta).
- La tarjeta real sigue sin validar: el HLE de PS1Recomp entrega los eventos
  de forma síncrona y la libcard PAL espera el modelo asíncrono de la BIOS.
- Documentación: `GOAL.md`, `docs/architecture/memory-card-research.md`,
  `docs/architecture/pc-saves.md` y
  `docs/architecture/duckstation-tooling.md`.

## Arranque normal

```bash
cd hp1-native
HP1_SKIP_CDINIT=1 HP1_PRELOAD_OVERLAY_DIR=1 HP1_FORCE_AUDIO_CONSUME=1 \
HP1_RING_FILL=1 HP1_MOVIE_ZERO_LBA=241521 HP1_TICK_TIMER=1 HP1_PAD_BRIDGE=1 \
PS1_DISPATCH_PERMISSIVE=1 \
  ./local/vendor/ps1-recomp/build/ps1Runtime/ps1Runtime \
  --config ./ps1recomp/hp1_runtime_loader.toml
```

No hace falta `PS1_CARD=1` para jugar. El lector de miembros del overlay usa
el HLE por defecto (`HP1_NO_OVERLAY_READ_HLE=1` vuelve al lector real).
