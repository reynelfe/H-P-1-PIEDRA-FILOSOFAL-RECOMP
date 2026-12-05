# `hp1-asl`

Decodificador, desensamblador y núcleo de VM de referencia para los scripts
ASL (Argonaut Strategy Language) de HP1 PS1.

## Estado

| Componente | Estado |
|---|---|
| Decodificador de palabra de 32 bits (opcode bajo, inmediato alto) | implementado |
| Palabras extra por opcode | implementado |
| Tabla TSV de opcodes | implementado (acepta el formato de las notas) |
| Desensamblador | implementado |
| Búsqueda heurística del inicio de código | implementado |
| Núcleo de VM con handlers inyectables | implementado |
| Handlers reales del juego | **pendiente** (fase 2) |
| Formato del encabezado/triggers | **pendiente** |

## Uso

```bash
# Resumen de una tabla de opcodes
cargo run -p hp1-asl -- table local/asl/opcodes.tsv

# Desensamblar un script, saltando una cabecera conocida
cargo run -p hp1-asl -- disasm local/asl/scripts/T1L1M000_007.asl \
  --table local/asl/opcodes.tsv --start-word 21 --strict

# Buscar el inicio de código y desensamblar
cargo run -p hp1-asl -- disasm local/asl/scripts/T1L1M000_007.asl \
  --table local/asl/opcodes.tsv --scan --strict

# JSON
cargo run -p hp1-asl -- disasm ... --json | jq .
```

`--strict` sale con código 2 si aparece un opcode desconocido. `--scan` prueba
hasta 64 inicios y elige el que decodifica más instrucciones conocidas sin
opcodes desconocidos y llegando al final; es una heurística, no una prueba.

## Formato de tabla

TSV con cabecera. Columnas aceptadas:

| Columna | Alias | Obligatoria |
|---|---|---|
| `opcode` | `code`, `number`, `num` | sí |
| `extra_words` | `extra`, `operands` | no (0) |
| `handler_address` | `handler`, `addr` | no |
| `name` | `mnemonic` | no (`OP_0xXXXX`) |
| `status` | — | no (`unknown`) |
| `confidence` | — | no (`unverified`) |

La tabla real de 359 opcodes se carga desde `local/asl/opcodes.tsv` (no se
versiona; procede de las notas del usuario). El repositorio no incluye la tabla
para no arrastrar una licencia ambigua.

## Extracción de scripts

`extract_scripts.py` usa el toolkit MIT
[OverSurge/PS1-Argonaut-Reverse](https://github.com/OverSurge/PS1-Argonaut-Reverse)
en `local/vendor/` para localizar los bloques `ScriptData` del DPSX dentro de
un WAD. Es un puente de arranque; el parser Rust de WAD es fase 1.5.

```bash
# El toolkit usa numpy/Pillow/pyquaternion; ejecútalo desde el venv local.
local/venv/bin/python tools/hp1-asl/extract_scripts.py \
  local/extracted/archive/T1L1M000.WAD local/asl/scripts
```

## Validación real

Con `T1L1M000.WAD` (Storyteller Room) se extrajeron 9 bloques `ScriptData`.
Cinco tienen una región de código limpia con la tabla de 359 opcodes:

| Bloque | Inicio (palabras) | Instrucciones | Desconocidos |
|---|---:|---:|---:|
| 002 | 37 | 347 | 0 |
| 003 | 4 | 55 | 0 |
| 005 | 6 | 100 | 0 |
| 007 | 21 | 1.377 | 0 |
| 008 | 5 | 260 | 0 |

Total: **2.139 instrucciones** decodificadas sin opcodes desconocidos. Los
bloques 000, 001, 004 y 006 no tienen una región limpia con esta heurística;
pueden ser datos/texto o usar variantes aún no documentadas.

## Seguridad

- Límite de 64 MiB por archivo de bytecode.
- `extra_words` máximo 32; opcodes máximo 4.096.
- Instrucción truncada, opcode desconocido, handler ausente, pc fuera de rango
  y límite de pasos son errores explícitos con pc y dirección.
- No se ignora ningún opcode en silencio.
- No se ejecuta código del juego: solo se decodifica bytecode.

## Pruebas

```bash
cargo test -p hp1-asl
cargo clippy -p hp1-asl --all-targets -- -D warnings
```

23 pruebas: decodificador, tabla, desensamblador, scan, VM, CLI, proptest.
