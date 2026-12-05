# Guardado de PC (plan D)

Estado: **implementado el runtime de guardado por CLI** (2026-11-28). La UI
de ranuras en Godot queda pendiente.

## Decisión

La libcard del overlay PAL no se puede cerrar con parches pequeños: sus dos
contextos (`0x88308`/`0x88318`) se reinician mutuamente cada VBlank y la HLE de
PS1Recomp no reproduce el modelo asíncrono de la BIOS. En vez de seguir
parcheando el chequeo, el port usa guardado de PC sobre el bloque de estado del
juego, como ya estaba decidido en `GOAL.md` (2026-11-22). La tarjeta real queda
para una fase posterior (PSXRecomp/LLE).

## Formato

`tools/hp1save.py` escribe `saves/slotN.hpsave`, un JSON con:

- `format`: 1.
- `slot`, `created_at`, `updated_at` (ISO-8601 con zona horaria).
- `frame`: VBlank en el que se tomó.
- `play_time_ms`: reservado (0 por ahora).
- `level`: tupla de localización (`0x7B5E8`, `0x7B5DC`, `0x7D338`, `0x7C800`).
- `main_state` / `saved_state`: `0x7759C` / `0x775A4`.
- `state_size`: `0x580`.
- `sha256`: checksum del blob.
- `state_b64`: bloque de estado `0x82404..0x82984` en base64.

La carga valida `format`, tamaño y SHA-256 antes de escribir nada. Después
restaura el bloque, la tupla y los estados principal/guardado.

## Uso

Guardar (el `--force-transition` salta el prólogo y carga el nivel para tener
un estado de gameplay):

```bash
python3 tools/hp1save.py save --slot 2 --force-transition --frame 6000
```

Cargar:

```bash
python3 tools/hp1save.py load --slot 2 --force-transition --frame 6000
```

Ver metadatos:

```bash
python3 tools/hp1save.py info --slot 2
```

El driver usa `PS1_STEP` (lockstep): avanza VBlanks exactos, lee/escribe RAM y
vuelca una captura. No depende del teclado ni del foco de la ventana. Los logs
y capturas quedan en `local/ps1recomp/build/dbg/hp1save/`.

## Bypass del aviso de tarjeta

`HP1_BOOT_LEVEL=4000` fuerza el estado 3 (carga de nivel) cuando el juego está
en estado 5/6, saltando el menú y el aviso de tarjeta. Es el mismo diagnóstico
que ya existía en `GOAL.md`; no es un fix de la libcard. El nivel carga
`T1L1M008.WAD` y el siguiente bloqueo es el puntero de script del actor (ver
`GOAL.md`), independiente de este sistema de guardado.

Además, el aviso «Ninguna TARJETA DE MEMORIA… ¿Continuar sin guardar?» se
intercepta **antes de dibujarse**: un watchpoint en la escritura de `0x7759C`
redirige el estado 6 a 3 con destino 4 (`[SKIP-CARD-WRITE]`). Al hacerlo fija
el descriptor de partida nueva PAL `0x823D9 = 01 01 00 07` (`T1L1M007`,
casa de los Dursley; `[NEW-GAME-DESC]`). El menú conserva su espera original
(3001 frames) para que el jugador elija «Empezar partida»; el estado 4 limpia
el efecto de entrada para que no se interprete como salida
(`HP1_NO_HOLD_STATE4=1` lo desactiva). Todo está activo por defecto, también
con `PS1_CARD=1`; único opt-out global: `HP1_NO_SKIP_CARD=1`. Traza:
`[SKIP-CARD-WRITE]` / `[NEW-GAME-DESC]` en el log del runtime.

## Prueba

1. Guardar en el frame 6000 con `--boot-level 4000`.
2. Cargar el mismo slot en una ejecución nueva.
3. Comprobar que el SHA-256 leído tras restaurar coincide con el guardado.
4. Avanzar 120 VBlanks y capturar; el estado debe seguir siendo coherente.

### Estado real (2026-11-28)

- `save`/`load` verificados en el frame 1800 (estado 6, aviso de tarjeta):
  el SHA-256 leído tras restaurar coincide (`88f02030…`) y la captura se
  recupera. La herramienta funciona.
- El bloque `0x82404..0x82984` es **estático** en menú/aviso; solo cambia con
  una escena cargada.
- Con `--force-transition` en el frame 6000 el juego carga el nivel (estado 4)
  y el guardado captura la sala del emblema: SHA-256 `3ade201b…`. La carga
  inmediata en una ejecución nueva restaura el mismo bloque y la **misma
  imagen** (`load_slot2_immediate.png`); el SHA-256 coincide.
- A los 120 VBlanks la pantalla pasa a negro: es el fundido/transición del
  propio nivel (el siguiente bloqueo es el puntero de script del actor), no
  un fallo del guardado. El estado principal sigue en 4.
- La tupla `0x7B5E8/0x7B5DC/0x7D338/0x7C800` devuelve valores altos
  (`0xC6…`, `0xB5…`, `0xFFFFFE01`) que no parecen índices de nivel; hay que
  verificar si en PAL la tupla está en otras direcciones o si son coordenadas
  fijas. El bloque de estado es lo que sostiene la restauración actual.
- Para guardados de gameplay completo hay que cerrar el puntero de script del
  nivel (`GOAL.md`, 2026-11-22); el guardado de PC ya está listo.

## Pendiente

- UI de ranuras en `hp1-godot` (crear, listar, cargar, borrar; fecha y tiempo).
- Acumular `play_time_ms` real desde el arranque.
- Resolver el puntero de script del nivel (`GOAL.md`, 2026-11-22) para que el
  guardado sea de una escena jugable y no solo del estado cargado.
- Fase de tarjeta real: migrar a PSXRecomp/LLE si se exige fidelidad total.
