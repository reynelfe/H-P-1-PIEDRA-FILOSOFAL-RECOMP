# WAD de HP1 PS1

Documento basado en la observación de `T1L1M000.WAD` y en la documentación
pública MIT de [OverSurge/PS1-Argonaut-Reverse](https://github.com/OverSurge/PS1-Argonaut-Reverse)
(`Documentation/WAD.md` y `WAD sections/DPSX.md`). No se copió código del
toolkit al repositorio; el puente local está en `tools/hp1-asl/extract_scripts.py`.

## 1. Cabecera y secciones

```
0x0  u32  offset al final del WAD  (en HP1: tamaño + 0x800)
0x4  "XSPT" (TPSX al revés) + u32 offset a la sección siguiente
     "XSPS" (SPSX) ...
     "FINU" (UNIF) ...
     "XSPL" (LPSX) ...
     "XSPD" (DPSX) ...
     "TROP" (PORT) ...
     " DNE" (END) ...
```

Los nombres se almacenan **al revés**. El offset de cada sección es relativo
al inicio del WAD y apunta al inicio de la sección siguiente. La sección `END`
cierra la cadena.

En `T1L1M000.WAD` (4.411.392 bytes) las secciones observadas son:

```
XSPT, XSPS, FINU, XSPL, XSPD, TROP, " DNE"
```

## 2. DPSX / XSPD

Contiene, sin huecos:

1. cabecera de sección (`XSPD`, tamaño, flags, contador de texturas únicas);
2. `0x800` bytes de datos de demo (en modo normal, relleno);
3. modelos 3D: `u32 count` + modelos;
4. animaciones: `u32 count` + animaciones;
5. (solo Croc) texturas legacy;
6. **scripts**: `u32 count` + `ScriptData[]`;
7. archivo de nivel.

### ScriptData

```
u32 word_count
u8  data[word_count * 4]
```

`data` es un bloque de palabras de 32 bits little-endian. No todo el bloque es
código: el prefijo contiene nombres, texto y descriptores; la longitud del
prefijo varía entre scripts.

## 3. Scripts observados en `T1L1M000.WAD`

| # | Bytes | Palabras | Inicio de código | Instrucciones | Desconocidos |
|---|---:|---:|---:|---:|---:|
| 000 | 2.044 | 511 | no encontrado | — | — |
| 001 | 1.068 | 267 | no encontrado | — | — |
| 002 | 1.724 | 431 | 37 | 347 | 0 |
| 003 | 268 | 67 | 4 | 55 | 0 |
| 004 | 1.740 | 435 | no encontrado | — | — |
| 005 | 472 | 118 | 6 | 100 | 0 |
| 006 | 6.060 | 1.515 | no encontrado | — | — |
| 007 | 5.956 | 1.489 | 21 | 1.377 | 0 |
| 008 | 1.140 | 285 | 5 | 260 | 0 |

Total decodificado: **2.139 instrucciones** con la tabla de 359 opcodes.
Los bloques 000, 001, 004 y 006 no tienen una región limpia con la heurística
`--scan`; pueden ser datos/texto o usar variantes no documentadas.

## 4. Extracción local

```bash
# Toolkit MIT en local/vendor (ignorado por Git)
python3 tools/hp1-asl/extract_scripts.py \
  local/extracted/archive/T1L1M000.WAD local/asl/scripts

# Desensamblar con la tabla de las notas
cargo run -p hp1-asl -- disasm local/asl/scripts/T1L1M000_007.asl \
  --table local/asl/opcodes.tsv --scan --strict
```

Los scripts y la tabla son datos locales; no se versionan.

## 5. Seguridad

- Validar que `word_count * 4` no desborda y cabe en la sección.
- Validar que la sección siguiente está dentro del WAD.
- Limitar el número de scripts y el tamaño de cada bloque.
- Un bloque sin inicio de código limpio no se fuerza: se marca como unresolved.
- No ejecutar bytecode durante la extracción.

## 6. Pendiente

- Parser WAD nativo en Rust (sin toolkit Python).
- Formato exacto del prefijo/trigger descriptors.
- Scripts de todos los WAD y cobertura de opcodes.
- Modelos, texturas, animaciones y audio.
