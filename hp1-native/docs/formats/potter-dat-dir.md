# POTTER.DIR / POTTER.DAT

Formato del archivo de datos de Argonaut usado por HP1 PS1. La descripción se
deriva de la observación directa de `POTTER.DIR` en **SLES-03663** (fuente
primaria, PAL) y **SLUS-01415** (NTSC-U), y de la coherencia con `POTTER.DAT`;
no se copió código de extractores de terceros.

## 1. POTTER.DIR

```
offset 0x00  entry_count  u32 LE
offset 0x04  entries      entry_count × 20 bytes
```

Cada entrada (20 bytes):

| Offset | Tamaño | Campo |
|---|---|---|
| 0x00 | 12 | nombre ASCII, NUL-padded (`AMERICAN.BIN`, `T1L1M000.WAD`) |
| 0x0C | 4 | `size` u32 LE |
| 0x10 | 4 | `offset` u32 LE, relativo al inicio de `POTTER.DAT` |

**Orden de campos:** `size` y luego `offset`. Se verificó con la coherencia
global: los offsets son crecientes, el máximo `offset + size` es
`492.175.872` y el tamaño declarado de `POTTER.DAT` es `492.177.408`
(diferencia de 1.536 bytes de padding/cola). Invertir los campos produce
offsets no monótonos y tamaños imposibles.

### Evidencia

| Métrica | SLES-03663 (PAL) | SLUS-01415 (NTSC-U) |
|---|---|---|
| `entry_count` | 202 | 202 |
| `4 + count×20` | 4.044 (exacto) | 4.044 (exacto) |
| `sum(size)` | 493.937.505 | 492.024.793 |
| `max(offset+size)` | 494.088.704 | 492.175.872 |
| `POTTER.DAT` | 494.090.240 | 492.177.408 |
| Último miembro | `UK_TEXT.IMG` @ 492.103.680 | `UK_TEXT.IMG` @ 492.103.680 |

- Nombres: `AMERICAN.BIN`, `AM_TEXT.IMG`, `DA_TEXT.IMG`, …, `T1L1M000.WAD`
  … `T1L9M006.WAD`, `UK_TEXT.IMG`.
- Offsets alineados a 0x100 (256 bytes): 0, 0x2800, 0x14800, 0x4C800, …
- Los huecos entre `offset + size` y el siguiente `offset` son de alineación
  (≤ 0xFF0), no datos.
- En SLES-03663 no hay solapamientos, duplicados ni entradas fuera de rango.

### Confianza

| Afirmación | Confianza |
|---|---|
| `entry_count` u32 LE | alta |
| nombre 12 bytes NUL-padded | alta |
| `size` antes de `offset` | alta (verificado por coherencia) |
| alineación 0x100 | media (observada, no garantizada) |
| mismos nombres/orden en PAL | alta para SLES-03663; media para otras ediciones |
| `EURO1.GAM` y `EURO2.GAM` comparten layout de DIR | media (verificar) |

## 2. POTTER.DAT

- Archivo plano, sin compresión ni cifrado observable.
- Cada miembro es un rango `[offset, offset+size)`.
- No hay cabecera propia: el índice está en el DIR.
- Los primeros bytes de `AMERICAN.BIN` y de los WAD se leen directamente.

## 3. Validaciones de seguridad

Al parsear un DIR:

1. `count ≤ (len - 4) / 20`; rechazar si no cabe.
2. Nombre: 1..12 bytes, ASCII imprimible, sin NUL interior, sin `/`, `\`,
   `:`, `..`, ni rutas absolutas.
3. `offset + size` sin overflow y ≤ tamaño del DAT (si se conoce).
4. Duplicados: se advierte; no se sobrescribe silenciosamente.
5. Solapamientos: se advierten; la extracción usa el rango declarado.
6. `count` máximo configurable (por defecto 65.536).
7. La extracción escribe solo bajo `--out`, con nombres saneados y sin seguir
   symlinks.

## 4. Extracción

```text
POTTER.DAT ──seek(offset)──▶ copiar(size) ──▶ out/<nombre>
```

Se usa un buffer acotado (1 MiB) y se verifica que se copiaron exactamente
`size` bytes. Si el DAT es más corto que `offset + size`, el miembro se marca
`available: false` y no se escribe sin `--partial`.

## 5. Preguntas abiertas

- ¿El orden del DIR es el orden físico del DAT en todas las versiones?
- ¿Hay miembros con tamaño 0 o nombres repetidos en PAL?
- ¿La alineación es siempre 0x100 o depende de la edición?
- ¿`POTTER.DAT` puede estar comprimido en alguna reedición? En esta copia no.

Cada respuesta debe verificarse contra una copia completa y, si es posible,
contra la edición PAL.
