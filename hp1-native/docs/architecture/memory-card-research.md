# Tarjeta de memoria: investigación comparativa (2026-11-28)

Estado: **investigación, sin fix aplicado**. Este documento separa lo observado
en el port PAL de lo que hacen otros proyectos de recompilación; no presenta
una solución como validada.

## 1. Qué se ve y por qué

La captura del juego muestra el aviso de la propia PS1:

> «Ninguna TARJETA DE MEMORIA insertada. Inserta una TARJETA DE MEMORIA con al
> menos un bloque libre en la ranura de la TARJETA DE MEMORIA 1. ¿Continuar sin
> guardar? Sí / No»

No es un fallo del port: es el camino que el juego toma cuando `_card_info` /
`_card_load` responden «no hay tarjeta». El runtime arranca **sin tarjetas** por
decisión de bring-up (`local/vendor/ps1-recomp/ps1Runtime/src/main_host.cpp`,
`PS1_CARD`), porque con tarjeta presente el juego se queda en la pantalla
«Comprobando TARJETA DE MEMORIA» (ver §4).

Las tarjetas del proyecto ya existen y están formateadas:

```
hp1-native/memcards/card1.mcd   131072 bytes  (128 KiB)
hp1-native/memcards/card2.mcd   131072 bytes
```

El directorio de bloques está en estado libre (`0xA0`), que es una tarjeta
formateada vacía. El runtime solo las usa si se arranca con `PS1_CARD=1` **y**
el directorio resuelto es el correcto. Sin `[paths] memcard_dir`, el runtime
busca `memcards/` relativo a su CWD (normalmente
`local/vendor/ps1-recomp/`), no a `hp1-native/`. Se añadió `memcard_dir` al
TOML del proyecto para que `PS1_CARD=1` use estas tarjetas.

## 2. Cómo lo resuelven otros proyectos

### PS1Recomp (el framework de este port)

- Implementa una tarjeta de 128 KiB (`MemoryCard`) con el protocolo SIO de
  comandos `52/57/53`, el flag de «tarjeta cambiada» y un sistema de ficheros
  de bloques (`card_fs.cpp`).
- Crea `memcards/card1.mcd` y `card2.mcd` en el primer arranque, ya formateadas.
- `[paths] memcard_dir` permite moverlas; cada sector escrito se vuelca al
  fichero inmediatamente para no perderlo al cerrar.
- Su caso validado es Crash Bandicoot: guarda y carga con tarjeta.
- La BIOS es HLE: `_card_info`/`_card_load`/`_card_write`/`_card_read` se
  resuelven en C++ y entregan los eventos `SwCARD`/`HwCARD` en el acto.

Referencia: <https://github.com/PS1Recomp/ps1-recomp> (`README.md`, sección
«Memory cards»).

### PSXRecomp (mstan / RetroPortingToolKit)

- Usa una **BIOS recompilada LLE** (OpenBIOS o BIOS retail) como kernel; el
  driver de tarjeta de la BIOS corre como código recompilado y habla SIO de
  verdad. La tarjeta es un `.mcd` de 128 KiB compatible con DuckStation,
  PCSX-Redux, Mednafen, etc.
- Su plan de validación exige guardar en el runtime, copiar el `.mcd` a
  DuckStation, cargarlo y comprobar que es el mismo save.
- Varios juegos de esa familia (Ape Escape, Mega Man X6, Valkyrie Profile,
  Tomba) tienen «memory-card save/load» validado y una UI de tarjetas en el
  launcher.
- **Ape Escape, issue #4**: el juego se quedaba en «Checking… MEMORY CARD».
  El protocolo de tarjeta era correcto (lecturas, tarjeta vacía, flag SwCARD y
  handler), pero había una **carrera de cambio de hilo** en la entrega del
  interrupt. Se arregló en el framework difiriendo el cambio de hilo
  cooperativo hasta un punto con estado de CPU coherente, no con un parche por
  juego.

Referencias:
- <https://github.com/mstan/psxrecomp>
- <https://github.com/mstan/psxrecomp/blob/master/docs/internal/PLAN.md>
- <https://github.com/mstan/ApeEscapeRecomp/blob/master/ISSUES.md> (issue #4)
- <https://github.com/mstan/MegaManX6Recomp> (`RELEASE_NOTES.md`)

### Proyecto de referencia HP1Recomp (USA)

El proyecto cuyas notas están en `local/artifacts/notes/hp1recomp/` eligió
**PSXRecomp** como framework principal y PS1Recomp solo como analizador. Sus
notas de fase 6 registran:

- creación de `card1.mcd` y `card2.mcd` de 131.072 bytes;
- selección de ranura y continuación normal;
- guardado en la ruta de la sala común, reinicio y carga posterior con la
  posición restaurada;
- duración de 49,5 minutos con actualizaciones de `card1.mcd`.

Ese es el precedente más directo: **HP1 (USA) sí funciona con tarjeta en
PSXRecomp/LLE**, y el flujo validado es el estándar `.mcd`, no un stub.

### Otros proyectos

- **RecompOne** (C#, inspirado en N64Recomp/XenonRecomp): el runtime simula la
  tarjeta; no requiere BIOS ni ficheros de Sony.
- **ValkyrieRecomp** (PSXRecomp): soporte de memory card y selector de disco.
- **MegaMan X6 / Tomba / Ape Escape**: `.mcd` estándar, guardados separados de
  los savestates, y launcher para elegir/crear tarjetas.

## 3. Lo que se midió en este port (2026-11-28)

Prueba con `PS1_CARD=1`, tarjetas del proyecto y secuencia de input:

```
PS1_CARD=1 HP1_SKIP_CDINIT=1 HP1_PRELOAD_OVERLAY_DIR=1 \
HP1_FORCE_AUDIO_CONSUME=1 HP1_RING_FILL=1 HP1_MOVIE_ZERO_LBA=241521 \
HP1_TICK_TIMER=1 HP1_PAD_BRIDGE=1 \
PS1_INPUT_SCRIPT="700:start,950:cross,1400:cross,3000:cross" \
PS1_BIOS_DEBUG=1 HP1_TRACE_STATE=1 PS1_DISPATCH_PERMISSIVE=1 \
ps1Runtime --config .../hp1_runtime_loader.toml
```

Secuencia de tarjeta observada:

```
[MemCard] slot 1 -> .../memcards/card1.mcd
[MemCard] slot 2 -> .../memcards/card2.mcd
B0:50  _new_card
B0:4E  _card_write(port=0, sector=0x3F) -> event 0x4
A0:AC  _card_load(port=0)               -> event 0x4
...
```

Después de esa secuencia el juego se queda en **«Comprobando TARJETA DE
MEMORIA»**, con `state=6`, el contador de frames del juego congelado y
`VSync: timeout` repetido. La captura
`local/ps1recomp/build/dbg/card_test/shot_03000.png` lo confirma.

Con la tarjeta ausente, en cambio, el juego muestra el aviso de la captura del
usuario y, al elegir «Sí», continúa. Es decir: **la tarjeta se detecta, pero la
comprobación no termina**.

## 4. Diagnóstico (hipótesis, no causa raíz cerrada)

La imagen de tarjeta no parece el problema: es un `.mcd` formateado, la
secuencia `_new_card`/`_card_write`/`_card_load` se ejecuta y los eventos
llegan. El bloqueo está en la **coreografía de finalización**: el HLE de
PS1Recomp termina la operación de tarjeta en el acto y entrega el evento
`SwCARD` dentro de la propia llamada, mientras que la libcard del overlay está
escrita para el modelo asíncrono de la BIOS (interrupt + cambio de hilo). Es el
mismo tipo de síntoma que Ape Escape #4, aunque el mecanismo exacto de este
runtime sea distinto.

Puntos concretos a revisar, en orden:

1. **Entrega asíncrona**: completar `_card_info`/`_card_write`/`_card_read` en
   un VBlank posterior (o en el drenaje de callbacks), no dentro del B0/A0.
2. **Flag de tarjeta cambiada por ranura**: `cardChangeAcked_` es global; dos
   ranuras pueden pisarse. La libcard espera un `changed` una vez y luego
   `done` por ranura.
3. **`_card_load` y `_card_info`**: confirmar si el juego espera `0x2000`
   (cambiada), `0x4` (hecho) o `0x100` (sin tarjeta) en cada llamada y en qué
   orden; comparar con una traza de DuckStation/PCSX-Redux con el mismo
   `.mcd`.
4. **Modelo de hilos**: si el handler de tarjeta bloquea el hilo del juego, el
   VSync no se sirve y el `VSync: timeout` realimenta el atasco. La solución
   de PSXRecomp fue diferir el cambio de hilo, no tocar la tarjeta.

## 5. Opciones

| Opción | Coste | Qué resuelve | Riesgo |
|---|---|---|---|
| A. `memcard_dir` + `PS1_CARD=1` | bajo | Quita el aviso de «sin tarjeta» y permite depurar la secuencia | El juego sigue atascado en «Comprobando» |
| B. Tarjeta asíncrona en PS1Recomp | medio | Ataque directo a la causa probable; mantiene el runtime actual | Hay que ajustar eventos, flags y timing; validar contra DuckStation |
| C. Migrar a PSXRecomp/LLE | alto | Es el camino del HP1Recomp de referencia, con tarjeta y saves ya validados | Rehacer el runtime, overlays y bring-up |
| D. Mantener sin tarjeta + saves de PC | bajo | Desbloquea el juego ya (elegir «Sí») | No usa la tarjeta real; el objetivo del usuario no se cumple |

Recomendación: **B** para conservar el trabajo actual, con **C** como plan de
respaldo si la libcard del overlay resulta incompatible con el HLE. Antes de
tocar código, conviene repetir la misma secuencia en DuckStation con
`card1.mcd` y comparar los eventos exactos; eso convierte la hipótesis en una
causa raíz medible.

## 6. Reproducción

- Log completo: `local/ps1recomp/build/dbg/card_test/runtime.log`.
- Captura: `local/ps1recomp/build/dbg/card_test/shot_03000.png`.
- Tarjetas: `memcards/card1.mcd`, `memcards/card2.mcd`.
- Config: `ps1recomp/hp1_runtime_loader.toml` (`[paths] memcard_dir`).

## 7. Herramientas de prueba lockstep (2026-11-28)

Para no depender del teclado ni del foco de la ventana se añadieron:

| Herramienta | Uso |
|---|---|
| `tools/ps1play.py` | Arranca el runtime en `PS1_STEP`, avanza VBlanks exactos, pulsa botones, vuelca VRAM y lee memoria. |
| `tools/ps1diff.py` | Diff de RAM por bloques entre dos frames (localizar variables de UI). |
| `tools/ps1diff_focus.py` | Diff fino de `0x87E00-0x88000`. |
| `tools/ps1poke_test.py` | Fuerza el estado del segundo contexto de tarjeta y captura el resultado. |

Ejemplo:

```bash
python3 tools/ps1play.py \
  --actions "700:start,950:cross,1400:cross,1830:cross,2000:cross" \
  --shot-at 1800,2100,2400
```

`--no-card` prueba el camino «continuar sin guardar». `--hold N` mantiene el
botón N frames. Las capturas y el log quedan en
`local/ps1recomp/build/dbg/ps1play*`.

### Resultado de la prueba

- El jugador automático llega al aviso «Ningún guardado Harry Potter… ¿Quieres
  crear uno? Sí / No» y al aviso «¿Continuar de todas formas?».
- `Cross` selecciona la opción por defecto (**No**); izquierda/derecha/arriba/
  abajo/Círculo no mueven la selección a **Sí**.
- `Cross` en «¿Continuar de todas formas?» devuelve al **menú principal**.
- Estado del chequeo: `0x88308` (primer contexto) llega a `0x1F`; `0x88318`
  (segundo contexto) se queda en `0x0B`; los flags `0x88378..0x88394` quedan a
  cero. Forzar `0x88318=0x1F` no persiste (el juego lo reescribe).
- Conclusión: el aviso no es un menú plenamente interactivo; es el camino de
  reserva mientras el chequeo de tarjeta no termina. El bloqueo está en el
  segundo contexto de la libcard, no en el mapeo del pad.

### Ajuste del puente de pad (2026-11-28)

El puente escribía el estado **mantenido** en `0x78DF0`; la función del juego
`FUN_00013A20` usa esa dirección para el **flanco** (`~prev & actual`). Se
cambió el puente a escribir el flanco (`pressed & ~prevPressed`). Efecto
medido: izquierda + Cross en el aviso de creación ya no vuelve directamente al
menú; pasa al aviso «¿Continuar de todas formas?». El guardado sigue sin
crearse porque el segundo contexto del chequeo (`0x88318`) permanece en
`0x0B`, pero el cambio confirma que la selección de dirección llega a la UI.

Siguiente objetivo: cerrar el segundo contexto del chequeo de tarjeta (o
sustituir la libcard por una ruta LLE/PSXRecomp) antes de tocar más la UI.


