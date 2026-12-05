# Formato PBP / PSISOIMG (PS1 Classics)

Documento basado en la observación directa de `EBOOT.PBP` (SLUS-01415) y en la
documentación pública del formato PBP. Las conclusiones dudosas se marcan como
tales.

## 1. Cabecera PBP

| Offset | Tamaño | Campo |
|---|---|---|
| 0x00 | 4 | magic `00 50 42 50` (`\0PBP`) |
| 0x04 | 4 | versión (u32 LE; observado `0x00010000`) |
| 0x08 | 4 | offset de `PARAM.SFO` |
| 0x0C | 4 | offset de `ICON0.PNG` |
| 0x10 | 4 | offset de `ICON1.PMF`/`ICON1.PNG` |
| 0x14 | 4 | offset de `PIC0.PNG` |
| 0x18 | 4 | offset de `PIC1.PNG` |
| 0x1C | 4 | offset de `SND0.AT3` |
| 0x20 | 4 | offset de `DATA.PSP` |
| 0x24 | 4 | offset de `DATA.PSX` |

Los offsets deben ser no decrecientes y menores que el tamaño del archivo. La
última sección termina al final del archivo. Un offset repetido implica sección
vacía (observado: `ICON1` y `PIC0` comparten offset; `SND0` y `DATA.PSP`
también).

### PARAM.SFO

- magic `\0PSF`, versión u32, `key_table_start` u32, `data_table_start` u32,
  `count` u32.
- Cada entrada (16 bytes): `key_offset` u16, `data_fmt` u16, `data_len` u32,
  `data_max_len` u32, `data_offset` u32.
- `data_fmt` 0x0404 = u32 LE; 0x0204 = UTF-8 (sin NUL); 0x0004 = bytes.

Campos usados para identificación: `DISC_ID`, `TITLE`, `CATEGORY`,
`DISC_VERSION`, `REGION`, `PSP_SYSTEM_VER`, `PARENTAL_LEVEL`, `BOOTABLE`.

## 2. Sección `DATA.PSX` (PSISOIMG)

```
0x000000  "PSISOIMG0000"            12 bytes
0x00000C  section_size              u32 LE
0x000010  padding / desconocido
0x000400  disc_id                   "_SLUS_01415" (16 bytes, NUL-padded)
0x000420  configuración PS1         (no usada por la herramienta)
0x001200  datos especiales          (título en claro en esta copia)
0x004000  tabla de bloques          0x20 bytes por entrada
0x100000  datos comprimidos         deflate crudo, bloques de 0x9300
section_size  fin de la sección
+0            "STARTDAT"             sección de arranque (si existe)
```

`section_size` es el desplazamiento desde el inicio de `PSISOIMG` hasta la
siguiente sección. En la copia observada: `0x10ABAC80` = 279.686.272 bytes;
`STARTDAT` aparece exactamente en `PSISOIMG + section_size`.

### Tabla de bloques

Cada entrada (32 bytes):

| Offset | Tamaño | Campo |
|---|---|---|
| 0x00 | 4 | `file_offset` (u32 LE): offset acumulado del bloque comprimido |
| 0x04 | 2 | `file_size` (u16 LE): bytes comprimidos |
| 0x06 | 2 | `force` (u16 LE): 0 = dejar cabecera; 1 = reescribir sync+MSF; 2 = modo PSP |
| 0x08 | 16 | primeros 16 bytes de SHA-1 del bloque descomprimido (0 = sin verificación) |
| 0x18 | 8 | padding |

Reglas de validación:

- `file_offset` del bloque *i* debe ser igual a `file_offset + file_size` del
  bloque *i-1* (sin huecos).
- `file_size` > 0 y ≤ 0x9400 (deflate puede crecer ligeramente).
- La tabla termina en la primera entrada con `offset == 0 && size == 0`.
- Capacidad máxima: 32.256 entradas (`(0x100000-0x4000)/0x20`), suficiente
  para más de 500.000 sectores.
- Cada bloque descomprime a exactamente `0x9300` bytes = 16 sectores de 2352.

### Compresión

Deflate **crudo** (sin cabecera zlib ni gzip). En Rust:
`flate2::read::DeflateDecoder`. Un bloque que no descomprima a `0x9300` es un
error de formato, no un bloque parcial.

### `force`

- `0`: se conservan los 15 primeros bytes del sector tal como están.
- `1`: se escribe `00 FF FF FF FF FF FF FF FF FF FF 00 MM SS FF` con
  `MM:SS:FF` derivado del LBA. La implementación usa `LBA + 150` (pregap de 2
  segundos) porque los sectores observados tienen esa relación; **pendiente de
  validar con una imagen que use `force=1`**.
- `2`: modo específico de PSP; la herramienta lo rechaza con error explícito.

### `STARTDAT`

Sección posterior con magic `STARTDAT`, versión, contadores y un PNG de
arranque (480×272). No se usa para extraer el juego; se registra su presencia y
tamaño. Un `STARTDAT` cortado no invalida el ISO, pero se advierte.

## 3. Observaciones de la copia SLUS-01415

- `DATA.PSX` = 279.693.737 bytes; `section_size` = 279.686.272.
- 9.196 bloques; 147.136 sectores observados.
- La tabla termina en `0x4BD80`; el resto hasta `0x100000` son ceros.
- Checksums SHA-1 de bloque: todos cero en esta copia (no se verifican).
- El PVD del ISO declara 256.146 sectores: **faltan 109.010**.
- Los MSF de los sectores almacenados siguen un patrón 10+6 (10 sectores
  consecutivos, salto de 6). Es consistente con una pista de datos con
  sectores XA/CD-DA intercalados que no se almacenan en el PBP. **Hipótesis
  abierta**: no se ha verificado contra una copia completa. La herramienta no
  depende de este patrón para extraer: usa el índice de bloque como índice de
  sector lógico.

## 4. Completitud

Una copia es `complete` solo si:

1. `observed_sectors >= volume_space_size` del PVD, y
2. el fin del mayor archivo del ISO (`lba + ceil(size/2048)`) es ≤
   `observed_sectors`, y
3. `POTTER.DAT` tiene al menos `max(offset + size)` del DIR.

Si falla cualquiera, el manifiesto lo marca y `extract` requiere `--partial`
para escribir miembros incompletos.

## 5. Seguridad

- Todos los offsets y tamaños se validan con aritmética checked.
- Se rechazan tablas no contiguas, bloques sobredimensionados, `section_size`
  fuera del archivo y sectores fuera de rango.
- La descompresión tiene un límite duro de `0x9300` por bloque y un límite
  global de sectores.
- No se sigue ningún puntero fuera del archivo ni se ejecuta código.
