# ADR-0003: Fuente del juego e identificación de versión

- **Estado:** aceptado
- **Fecha:** 2026-11-15

## Contexto

La copia disponible no es un BIN/CUE: es un `EBOOT.PBP` de PS1 Classics para
PSP (contenedor PBP + `PSISOIMG0000` + sectores comprimidos con deflate). El
proyecto debe aceptar ambos formatos sin obligar al usuario a convertir nada
manualmente.

Además, un port fiel no puede asumir una versión: PAL y NTSC pueden diferir en
ejecutable, overlays, textos, audio y direcciones. Hay que identificar antes de
extraer.

## Decisión

### 1. Formatos de entrada admitidos

| Formato | Detección | Estado |
|---|---|---|
| PBP PS1 Classics (PSP/PS3) | magic `\0PBP` y `PSISOIMG0000` | implementado |
| BIN + CUE (2352/2336/2048) | extensión `.cue` o `.bin` + sync/`CD001` | implementado en fase 0 |
| ISO 2048 | `CD001` en sector 16 | implementado en fase 0 |
| CHD | cabecera `MComprHD` | fase 2 (no crítico) |
| ZIP/7z | no se admite como fuente | rechazado |

El PBP se lee **sin KEYS.BIN ni claves de Sony**: el `PSISOIMG` de esta copia
usa deflate, no cifrado. Si un PBP futuro usa cifrado, la herramienta debe
rechazarlo con un mensaje claro, no intentar descifrarlo.

### 2. Identificación mínima

Para aceptar una copia se exige:

- `DISC_ID` del `PARAM.SFO` (PBP) o serial del volumen ISO.
- Nombre del ejecutable de arranque (`SYSTEM.CNF` → `BOOT=`).
- `SYSTEM.CNF` íntegro (62 bytes en esta edición).
- Cabecera PS-X EXE del ejecutable (magic, entry, load address, text size).
- `POTTER.DIR` parseable y coherente con el tamaño de `POTTER.DAT`.
- Hash SHA-256 de la fuente y de los archivos pequeños de identificación.

Región: `SLUS`/`SCUS` → NTSC-U; `SLES`/`SCES` → PAL; `SLPS`/`SCPS`/`SLPM` →
NTSC-J. `DISC_VERSION` se registra, no se interpreta como compatibilidad.

### 3. Política ante versiones desconocidas

- Por defecto: **rechazar** la extracción completa si el serial o la firma no
  están en la tabla de versiones conocidas.
- `--explore`: permite leer e inspeccionar sin escribir archivos, con
  advertencias y sin afirmar compatibilidad.
- `--allow-unknown` (solo desarrollo): permite extraer, marcando el manifiesto
  con `compatibility: "unverified"`. Nunca se usa en CI con datos reales.

### 4. Completitud

Un PBP puede estar truncado o "recortado". La herramienta compara:

- sectores observados (`bloques × 16`) contra `volume_space_size` del PVD;
- extensión máxima de los archivos del ISO contra los sectores observados;
- tamaño disponible de `POTTER.DAT` contra el máximo `offset + size` del DIR;
- sección `STARTDAT` posterior al `PSISOIMG` (si existe).

Si algo no cuadra: `complete: false`, lista de sectores faltantes y de
miembros no disponibles. `extract` se niega a extraer miembros incompletos
salvo `--partial`.

### 5. Copia de trabajo

- La fuente se abre en **solo lectura**; nunca se modifica.
- Los archivos extraídos van a `local/` (ignorado por Git) o al `--out` que
  indique el usuario.
- No se copian datos del juego al repositorio ni a los tests.

## Consecuencias

- La herramienta funciona sin BIOS y sin conexión.
- El manifiesto es la frontera entre "copia del usuario" y "proyecto".
- Un PBP incompleto no bloquea el desarrollo de la herramienta, pero sí el
  port completo: hace falta una copia íntegra.
- Las direcciones de las notas PAL no se reutilizan sin verificar el binario
  NTSC-U.

## Evidencia de las copias actuales

- **Primaria:** BIN/CUE PAL `SLES-03663`, 260.519/260.519 sectores,
  `SLES_036.63`, `EURO2.GAM`, `POTTER.DIR` con 202 entradas, `POTTER.DAT` de
  494.090.240 bytes, 202/202 miembros. Ver `docs/versions/sles-03663.md`.
- **Secundaria:** PBP NTSC-U `SLUS-01415`, 256.146 sectores declarados y
  147.136 observados; sirvió para validar la detección de copias recortadas.
  Ver `docs/versions/slus-01415.md`.
