# `hp1-disc`

Herramienta Rust de solo lectura para identificar una copia de HP1 PS1 y
extraer sus archivos. Fase 0 del proyecto.

## Subcomandos

| Comando | Qué hace |
|---|---|
| `identify <fuente>` | Identifica serial, región, ejecutables, volumen, sectores y archivo. `--json` emite el manifiesto. |
| `extract <fuente> --out <dir>` | Extrae archivos del ISO (`--what files`), miembros del DAT (`archive`), imagen cruda (`bin`) o `all` (= files + archive, sin la imagen cruda). |
| `manifest <fuente>` | Genera el manifiesto sin extraer (`--out` opcional). |
| `inspect-dir --dir <DIR> --dat <DAT>` | Valida un par DAT/DIR ya extraído. |
| `verify <fuente>` | Identifica, comprueba completitud y sale con código 2 si falta algo. |

## Códigos de salida

| Código | Significado |
|---|---|
| 0 | correcto (en `verify`: completo) |
| 1 | error de formato, E/S o argumentos |
| 2 | `verify`: copia incompleta o miembros ausentes |

## Formatos

- **PBP PS1 Classics:** `PSISOIMG0000` + deflate crudo + tabla de bloques.
- **BIN/CUE:** 2352/2336/2048; pista de datos `MODE1`/`MODE2`.
- **ISO:** 2048.
- **POTTER.DIR/DAT:** u32 count + entradas de 20 bytes.

## Seguridad

- No escribe fuera de `--out`.
- Rechaza nombres con `/`, `\`, `:`, `..`, controles o nombres ocultos.
- Valida todos los offsets con aritmética checked.
- Limita la descompresión a 0x9300 por bloque y el DIR a 4 MiB.
- No ejecuta código del juego, no usa BIOS y no descifra contenido.
- `--partial` omite lo ausente; nunca escribe un archivo truncado como si
  estuviera completo.

## Pruebas

```bash
cargo test                 # unitarias + integración + proptest
cargo test --test synthetic
cargo clippy --all-targets -- -D warnings
```

Los tests generan un disco sintético (PBP y BIN/CUE) con ISO9660, PS-X EXE,
`POTTER.DIR/DAT` y miembros conocidos. No se usa ninguna copia real.

## Validación real

Contra `SLES-03663` (BIN/CUE PAL, 612.740.688 bytes):

- 260.519/260.519 sectores, 202/202 miembros.
- 202 hashes de miembro comparados con los archivos extraídos: 0 diferencias.
- SHA-256 de `POTTER.DAT` extraído = el del manifiesto.
