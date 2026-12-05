# VM ASL (strat scripts)

Estado: **decodificador y desensamblador implementados; VM de referencia con
handlers inyectables; semántica de los opcodes pendiente de validación
diferencial.**

## Modelo confirmado por la observación

- Una instrucción ocupa **una palabra de 32 bits**: opcode en los 16 bits
  bajos, inmediato con signo en los 16 bits altos.
- Algunos opcodes consumen **palabras extra** que son datos, no instrucciones.
  La tabla local de 359 opcodes reparte: 335 con 0 extra, 19 con 1, 2 con 2 y
  3 con 5.
- Los scripts se almacenan en el `DPSX` del WAD como bloques `ScriptData`:
  `u32 count` (en palabras) + `count × 4` bytes.
- El prefijo de cada bloque no tiene longitud fija: contiene nombres, texto y
  descriptores. El inicio de código se localiza con una heurística de
  decodificación (`--scan`) o con un offset conocido (`--start-word`).

## Herramienta

`tools/hp1-asl` (Rust):

- `decoder`: palabra → `{opcode, imm, extra, size_words}`.
- `table`: TSV de opcodes con alias de columnas; valida duplicados y límites.
- `disasm`: desensamblador + `scan_start`.
- `vm`: `Vm` (registros, globals, pila, triggers, pc, base), `Handler`,
  `Interpreter`; un opcode sin handler o fuera de tabla es error explícito.
- CLI: `table`, `disasm --table … [--scan|--start-word] [--strict] [--json]`.

## Validación real (2026-11-15)

Se extrajeron los 9 bloques `ScriptData` de `T1L1M000.WAD` (Storyteller Room)
con el toolkit MIT OverSurge/PS1-Argonaut-Reverse, y se decodificaron con la
tabla de 359 opcodes de las notas:

| Bloque | Inicio | Instrucciones | Desconocidos |
|---|---:|---:|---:|
| 002 | 37 | 347 | 0 |
| 003 | 4 | 55 | 0 |
| 005 | 6 | 100 | 0 |
| 007 | 21 | 1.377 | 0 |
| 008 | 5 | 260 | 0 |

Total: **2.139 instrucciones** sin opcodes desconocidos. Los bloques 000,
001, 004 y 006 no tienen región limpia con esta heurística; quedan pendientes.

### Opcodes más frecuentes (5 scripts limpios)

| Opcode | Usos |
|---|---:|
| `push_signed16` | 277 |
| `load_global` | 171 |
| `load_local` | 165 |
| `push32` | 129 |
| `store_local` | 127 |
| `load_actor_field` | 119 |
| `branch_zero` | 108 |
| `store_global` | 83 |
| `jump` | 79 |
| `branch_nonzero` | 62 |
| `bit_and` | 61 |
| `subtract_wrapping` | 58 |
| `multiply_q12` | 44 |
| `call` | 43 |
| `add_wrapping` | 41 |

La presencia de `multiply_q12` e `interpolate_wrapping_q12` confirma que la VM
usa **punto fijo Q12** en operaciones de gameplay; no se sustituirá por
`float`.

## Tabla de opcodes (esquema)

| Campo | Descripción |
|---|---|
| `opcode` | número (hex) |
| `name` | nombre provisional o confirmado |
| `extra_words` | palabras extra que consume |
| `handler_address` | dirección del handler en el ejecutable de referencia |
| `status` | `unknown` / `documented` / `implemented` / `validated` |
| `confidence` | alto/medio/bajo |
| `tests` | casos disponibles |

Plantilla: [`opcodes-template.tsv`](opcodes-template.tsv).

La tabla real (`local/asl/opcodes.tsv`) **no se versiona**: procede de las
notas del usuario y su licencia no está clara. El repositorio solo incluye el
parser y la plantilla.

## Pendiente

1. Formato exacto del encabezado de script y de los descriptores de trigger.
2. Localizar la tabla de handlers de `EURO2.GAM` y compararla con las
   direcciones de las notas PAL (`EURO1.GAM`); no se reutilizan sin verificar.
3. Implementar handlers con evidencia y pruebas por opcode.
4. Comparar la VM contra el manejador original en PCSX-Redux.
5. Resolver los 4 bloques sin región limpia.
6. Extraer scripts de todos los WAD y medir cobertura de opcodes.

## Reglas

- Un opcode desconocido no se ignora: se registra y se detiene el flujo.
- No se inventan nombres definitivos; se marcan como provisionales.
- Los cambios de flujo se validan con trazas, no por inspección visual.
- `multiply_q12`/`interpolate_wrapping_q12` se implementan en punto fijo.
