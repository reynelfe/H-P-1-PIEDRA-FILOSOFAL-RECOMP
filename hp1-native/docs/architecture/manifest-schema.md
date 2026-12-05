# Manifiesto de contenido (`manifest.json`)

El manifiesto describe la copia del usuario y el resultado de la extracción.
No contiene binarios ni rutas absolutas. Es reproducible: mismos bytes de
entrada + misma versión de la herramienta = mismo JSON (sin timestamps).

## Esquema (versión 1)

```json
{
  "schema_version": 1,
  "tool": {"name": "hp1-disc", "version": "0.1.0"},
  "source": {
    "kind": "bin_cue",
    "file_name": "game.cue",
    "data_file": "game.bin",
    "bytes": 612740688,
    "sha256": "…"
  },
  "identification": {
    "platform": "ps1",
    "edition": "Retail disc image (BIN/CUE)",
    "region": "PAL",
    "serial": "SLES-03663",
    "title": "Harry Potter and the Philosopher's Stone (Europe) (Es,It,Pt)",
    "executable": "SLES_036.63",
    "main_executable": "EURO2.GAM",
    "boot_file": "SYSTEM.CNF",
    "compatibility": "known"
  },
  "disc": {
    "volume_id": "SLES_03663",
    "system_id": "PLAYSTATION",
    "sector_size": 2352,
    "volume_space_sectors": 260519,
    "observed_sectors": 260519,
    "complete": true,
    "missing_sectors": 0,
    "files": [
      {
        "path": "SLES_036.63",
        "lba": 24,
        "size": 57344,
        "available": true,
        "sha256": "…",
        "psx_exe": {
          "entry": 1064424,
          "text_addr": 1048576,
          "text_size": 55296,
          "load_addr": 2148532224
        }
      }
    ]
  },
  "cue": {
    "tracks": 1,
    "data_track": 1,
    "data_mode": "MODE2/2352",
    "sector_size": 2352,
    "data_file": "game.bin"
  },
  "archive": {
    "dir_file": "POTTER.DIR",
    "dat_file": "POTTER.DAT",
    "entry_count": 202,
    "dat_size": 494090240,
    "dat_available": 494090240,
    "members": [
      {
        "name": "AMERICAN.BIN",
        "offset": 0,
        "size": 8974,
        "available": true,
        "sha256": "…"
      }
    ]
  },
  "warnings": [],
  "errors": []
}
```

## Reglas

- `schema_version` se incrementa ante cambios incompatibles.
- `source.kind`: `pbp`, `bin`, `bin_cue`, `iso`.
- `source.data_file`: BIN real cuando la entrada es un CUE (opcional).
- `cue`: metadatos de la hoja CUE (opcional).
- `pbp`: metadatos de `PSISOIMG` (versión, `section_size`, bloques, fingerprint
  de la tabla y estado de `STARTDAT`). Opcional.
- `sha256` de archivos grandes es opcional (`--hash-large`); si no se calcula,
  el campo se omite, no se inventa.
- `available` indica si el rango está dentro de los datos presentes.
- `warnings` son informativos; `errors` implican que la extracción falló.
- No se incluyen rutas absolutas, nombres de usuario ni timestamps.
- Los hashes son identificadores, no material de reconstrucción.

## Ejemplo mínimo (datos sintéticos)

Ver `tests/synthetic-data/` (generado por las pruebas; no se versiona el
contenido del juego).

## Validación

- `serde` con campos obligatorios y `deny_unknown_fields` en la lectura.
- Test de snapshot con `insta` sobre un disco sintético.
- Test de que el JSON no contiene `"/home/"`, `"C:\\"` ni rutas del sistema.
- Test de que un cambio de versión de esquema rompe la lectura antigua.
