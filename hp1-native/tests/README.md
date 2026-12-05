# Pruebas

| Directorio | Contenido |
|---|---|
| `synthetic-data/` | Generador y documentación de discos sintéticos |
| `formats/` | Casos de formato (se llenará en fase 1) |
| `traces/` | Comparaciones diferenciales (fase 2; las trazas reales van a `traces-private/`) |
| `screenshots/` | Golden visuales (fase 3; no se versionan si contienen arte) |
| `audio/` | Comparaciones de audio (fase 4) |

Las pruebas de fase 0 están en `tools/hp1-disc/tests/` porque pertenecen a la
herramienta. `tests/` queda para los artefactos del runtime.
