# hp1-native

Port nativo, moderno y multiplataforma de **Harry Potter and the Philosopher's
Stone / Sorcerer's Stone (PlayStation 1)**. Proyecto de interoperabilidad y
preservación: **no incluye ni distribuye ningún recurso del juego**.

> **Aviso de no afiliación.** Harry Potter es una marca de Warner Bros.
> Entertainment Inc. Este proyecto no está afiliado ni respaldado por Warner
> Bros., Electronic Arts, Argonaut Games, Sony Interactive Entertainment ni
> ninguna de sus filiales. Es un proyecto independiente de ingeniería inversa
> limpia para interoperar con una copia legalmente adquirida por el usuario.

## Estado actual

| Fase | Entregable | Estado |
|------|------------|--------|
| 0 | `hp1-disc`: identificación, lectura PBP/BIN/CUE, ISO9660, extracción DAT/DIR, manifiesto | **implementado; validado contra SLES-03663 y datos sintéticos** |
| 1 | Importación Ghidra, mapa de funciones, PSY-Q, VM ASL | **Ghidra + mapa + desensamblador ASL implementados; handlers y assets pendientes** |
| 2 | Prueba de recompilación y harness diferencial | **PoC PS1Recomp: 1.515 funciones recompiladas; runtime compila y ejecuta; loader real completa `LEGAL.IMG` y salta al overlay (`0x5B274`); hitos G1–G5 cerrados (título, idioma, menú y prólogo); escena 3D jugable pendiente** |
| 3 | Runtime PS1 y primera escena caminable | diseñado, no implementado |

### Hitos del bring-up (fase 2)

| Hito | Estado |
|------|--------|
| G1 — El parser del WAD avanza (`XSPT` → `END `) | ✅ |
| G2 — Carga inicial completa sin halts | ✅ |
| G3 — Frame con geometría y texturas | ✅ |
| G4 — Frame visible de juego (título, idioma, menú, prólogo) | ✅ |
| G5 — Input del pad (menú navegable) | ✅ |
| Escena 3D jugable (hall de Hogwarts) | **bloqueada**: el frame handler del estado 3 no vuelve al cargar `T1L1M007.WAD` |

El detalle vivo está en [`GOAL.md`](GOAL.md) y en el
[handoff del 2026-12-02](docs/session-notes/2026-12-02-handoff.md).

### Persistencia de artefactos

El trabajo de bring-up se guarda **dentro del proyecto**, no en `/tmp`:

- `local/ps1recomp/build/`: build vivo (configuración, C++ generado, logs de
  CMake/runtime, `vram.ppm`, `pacing.log`).
- `local/artifacts/`: archivo histórico (config, generado, logs, métricas,
  capturas y notas). Ver el
  [`inventario de artefactos`](docs/session-notes/artifacts-inventory.md).

`ps1recomp/build_loader.sh` escribe en `local/ps1recomp/build/`; ninguna
herramienta del proyecto usa `/tmp/opencode`.

El repositorio no distribuye binarios del juego ni un runtime jugable. El
runtime del PoC se construye localmente a partir de PS1Recomp y de la copia
del usuario; ver [`ps1recomp/README.md`](ps1recomp/README.md).

La **copia original PAL sí es jugable en DuckStation** (AppImage
`0.1-12640-gbb4e9ac5e`, BIOS `scph7502` PAL): arranca con el logo de
PlayStation/SCEE y los logos de Warner Bros./EA Games. El `SCPH5502.bin` local
no está en la base de datos de DuckStation; ver `bios/README.md` (ignorado por
Git). El port ya muestra título, idioma y menú, pero todavía no la escena
jugable.

### Copia primaria

La fuente de trabajo es el BIN/CUE PAL
`Harry Potter and the Philosopher's Stone (Europe) (Es,It,Pt)`,
serial **SLES-03663**, con **260.519/260.519 sectores** y **202/202 miembros**
de `POTTER.DAT` disponibles. `hp1-disc verify` la marca `COMPLETO` sin avisos.

Detalle, hashes y cabeceras PS-X EXE en
[`docs/versions/sles-03663.md`](docs/versions/sles-03663.md).

> Nota de versión: el ejecutable principal es **`EURO2.GAM`** (entry
> `0x5b274`), no el `EURO1.GAM` de las notas PAL (`SLES-03662`), y tampoco el
> `US.GAM` de NTSC-U (`SLUS-01415`). Las direcciones no se reutilizan sin
> verificar.

La copia secundaria NTSC-U (`EBOOT.PBP`, `SLUS-01415`) resultó estar
**incompleta**: declaraba 256.146 sectores y solo aportaba 147.136. La
herramienta lo detecta y marca `complete: false`. Se conserva el análisis en
[`docs/versions/slus-01415.md`](docs/versions/slus-01415.md) como referencia y
como caso de prueba de la detección de copias recortadas.

## Requisitos

- Rust estable (probado con 1.100).
- Para el runtime futuro: C++20, CMake ≥ 3.24, SDL3.
- Una copia legal del juego. **No se necesita BIOS para el port**: el
  runtime de PS1Recomp usa HLE y psxrecomp usa OpenBIOS por defecto. Los BIOS
  en `bios/` son solo referencia local para emuladores de validación y no se
  versionan ni se distribuyen.

## Uso

```bash
cd hp1-native

# Identificar la copia (PBP, BIN o CUE)
cargo run -p hp1-disc -- identify "../Harry Potter and the Philosopher's Stone (Europe) (Es,It,Pt).cue"

# Identificar y emitir JSON
cargo run -p hp1-disc -- identify "../Harry Potter and the Philosopher's Stone (Europe) (Es,It,Pt).cue" --json

# Extraer archivos del ISO y el archivo POTTER.DAT/DIR a local/
cargo run -p hp1-disc -- extract "../Harry Potter and the Philosopher's Stone (Europe) (Es,It,Pt).cue" \
  --out local/extracted --what files

# Extraer también los miembros del archivo (202 en SLES-03663)
cargo run -p hp1-disc -- extract "../Harry Potter and the Philosopher's Stone (Europe) (Es,It,Pt).cue" \
  --out local/extracted --what archive

# Inspeccionar un par DAT/DIR ya extraído
cargo run -p hp1-disc -- inspect-dir --dir local/extracted/POTTER.DIR \
  --dat local/extracted/POTTER.DAT

# Verificar hashes y completitud (exit 2 si falta algo)
cargo run -p hp1-disc -- verify "../Harry Potter and the Philosopher's Stone (Europe) (Es,It,Pt).cue"
```

`extract` nunca escribe fuera de `--out`; rechaza nombres con separadores,
`..`, rutas absolutas y entradas que excedan el tamaño del DAT. Con
`--partial` permite extraer lo que exista de una imagen incompleta y lo marca
en el manifiesto.

## Estructura

```
hp1-native/
├── tools/hp1-disc/        Herramienta Rust de identificación y extracción
├── tools/hp1-asl/         Decodificador, desensamblador y VM ASL
├── tools/ghidra/          Importación reproducible y exportación de símbolos
├── ps1recomp/             Receta del PoC: build, post-proceso y TOML del runtime
├── patches/ps1recomp/     Parche de runtime sobre PS1Recomp (GPL-3.0)
├── runtime/               Esqueleto C++ (versión; runtime jugable en fase 3)
├── generated/             Código generado (nunca se edita a mano)
├── docs/adr/              Decisiones de arquitectura
├── docs/architecture/     Alcance, capas, harness diferencial, manifiesto
├── docs/formats/          PBP, ISO9660/PS1, POTTER.DAT/DIR
├── docs/versions/         Versiones identificadas y hashes de referencia
├── tests/                 Datos sintéticos y pruebas de formato
└── packaging/             Empaquetado futuro
```

## Documentos de entrada

1. [`docs/architecture/scope.md`](docs/architecture/scope.md) — alcance, metas y anti-metas.
2. [`docs/architecture/overview.md`](docs/architecture/overview.md) — arquitectura por capas.
3. [`docs/adr/0001-hybrid-port-strategy.md`](docs/adr/0001-hybrid-port-strategy.md) — estrategia híbrida.
4. [`docs/adr/0002-recompiler-selection.md`](docs/adr/0002-recompiler-selection.md) — PS1Recomp vs psxrecomp.
5. [`docs/adr/0003-disc-source-and-identification.md`](docs/adr/0003-disc-source-and-identification.md) — PBP/BIN y verificación.
6. [`docs/adr/0004-tooling-and-platform.md`](docs/adr/0004-tooling-and-platform.md) — Rust, C++20, SDL3 y CMake.
7. [`docs/adr/0005-ip-provenance.md`](docs/adr/0005-ip-provenance.md) — propiedad intelectual y procedencia.
8. [`docs/functions/euro2-map.md`](docs/functions/euro2-map.md) — 1.197 funciones de `EURO2.GAM`.
9. [`docs/asl/README.md`](docs/asl/README.md) — VM ASL y 2.139 instrucciones reales decodificadas.
10. [`docs/formats/wad.md`](docs/formats/wad.md) — WAD y bloques `ScriptData`.
11. [`docs/architecture/ps1recomp-poc.md`](docs/architecture/ps1recomp-poc.md) — PoC de recompilación y bring-up.
12. [`docs/backlog.md`](docs/backlog.md) — orden de trabajo por dependencias.
13. [`ps1recomp/README.md`](ps1recomp/README.md) — receta reproducible y variables del runtime.

## Git y datos del juego

El repositorio es el directorio **padre** de `hp1-native/` e incluye también
`hp1-godot/`. El `.gitignore` raíz y el de este directorio excluyen el
BIN/CUE original, los BIOS, los datos extraídos y todos los artefactos de
build. No muevas la copia del juego dentro de `hp1-native/`: el CI rechaza
cualquier `.bin`, `.cue`, `.pbp`, `.dat`, `.dir`, `.gam` o `.wad` versionado.

El CI vive en `.github/workflows/ci.yml` (raíz del repositorio) y ejecuta
`cargo fmt`, `clippy`, `test`, el build release y la comprobación de que no
se haya colado dato del juego.

## Política de datos

- El repositorio no contiene archivos del juego, BIOS, KEYS.BIN ni recursos
  extraídos.
- `local/`, `extracted/`, `original-game/`, `generated/recomp/`,
  `traces-private/`, `bios/` y `build/` están ignorados por Git.
- Los hashes del juego solo se usan para identificar versiones; no se
  publican como mecanismo de reconstrucción.
- No hay telemetría. Ningún dato del juego sale del equipo por defecto.

## Licencia

Código propio: **GPL-3.0-or-later** (ver [`../LICENSE`](../LICENSE) y
[`LICENSES/README.md`](LICENSES/README.md)). Las dependencias conservan sus
licencias. El código de terceros sin licencia explícita **no se copia**; solo
se usa como referencia documental. El parche de
[`patches/ps1recomp`](patches/ps1recomp/README.md) deriva de PS1Recomp
(GPL-3.0), por lo que el proyecto mantiene esa misma licencia.
