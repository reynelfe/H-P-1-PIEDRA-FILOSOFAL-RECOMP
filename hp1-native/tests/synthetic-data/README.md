# Datos sintéticos

Las pruebas **no usan una copia del juego**. `tests/common/mod.rs` genera en
un directorio temporal:

- un BIN de 64 sectores de 2352 bytes con sync/MSF y modo 2;
- un ISO9660 mínimo con PVD, root dir, `SYSTEM.CNF`, `SLES_999.99`,
  `TEST.GAM`, `POTTER.DIR`, `POTTER.DAT` y `MOVIES/TEST.STR`;
- un PBP con `PSISOIMG0000`, tabla de bloques, deflate y `STARTDAT`;
- un CUE que apunta al BIN.

Contenido: solo patrones (`0xAA`, `0xBB`) y nombres ficticios. No hay
texturas, audio, texto ni código del juego.

## Uso

```bash
cargo test --test synthetic
```

Casos cubiertos:

- identificación de PBP y BIN/CUE;
- extracción de archivos y miembros;
- comparación de la imagen cruda extraída con el BIN original;
- detección de ISO incompleta y de miembros ausentes;
- `--partial`;
- hashes de miembros;
- snapshot del manifiesto;
- rechazo de PBP truncado y de CUE sin BIN;
- proptest de `POTTER.DIR` y `PARAM.SFO`;
- CLI (`identify`, `verify`, `extract`) y código de salida 2.
