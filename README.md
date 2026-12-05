# HP1 · La Piedra Filosofal · Recomp

Recompilación e ingeniería inversa de **Harry Potter and the Philosopher's
Stone / Sorcerer's Stone (PlayStation 1)** para llevarlo a PC, con runtime
nativo y herramientas de preservación.

[![CI](https://github.com/reynelfe/H-P-1-PIEDRA-FILOSOFAL-RECOMP/actions/workflows/ci.yml/badge.svg)](https://github.com/reynelfe/H-P-1-PIEDRA-FILOSOFAL-RECOMP/actions/workflows/ci.yml)

> **Estado:** proyecto de *bring-up*. El recomp arranca el loader real, salta
> al overlay y muestra título, selector de idioma, menú principal y prólogo.
> La **escena 3D jugable todavía no se alcanza**. No es un port jugable.

> **Aviso de no afiliación.** Harry Potter es una marca de Warner Bros.
> Entertainment Inc. PlayStation es una marca de Sony Interactive
> Entertainment. Este proyecto no está afiliado ni respaldado por Warner
> Bros., Electronic Arts, Argonaut Games ni Sony. Es un proyecto independiente
> de interoperabilidad para una copia legalmente adquirida por el usuario.

> **Sin datos del juego.** Este repositorio **no incluye** el BIN/CUE, BIOS,
> `POTTER.DAT`, WADs, texturas, audio, vídeo, saves ni capturas del juego. El
> CI rechaza cualquier archivo de ese tipo. Necesitas tu propia copia legal.

## Qué es este repositorio

Un monorepo con las tres piezas del proyecto:

| Directorio | Contenido |
|---|---|
| [`hp1-native/`](hp1-native/) | Herramientas Rust de disco y ASL, documentación de ingeniería inversa, esqueleto del runtime C++, receta del PoC y parche de PS1Recomp. |
| [`hp1-godot/`](hp1-godot/) | Proyecto Godot para inspeccionar los volcados de VRAM del runtime (informe de frames, `nonblack`/`luma`/`diff`). |
| `.github/workflows/` | CI: `fmt`, `clippy`, tests, build release y comprobación de que no se versiona ningún dato del juego. |

La fuente de trabajo es la copia PAL **SLES-03663** (`EURO2.GAM`, entry
`0x5B274`), verificada completa: **260.519/260.519 sectores** y **202/202
miembros** de `POTTER.DAT`. La copia NTSC-U `SLUS-01415` conservada es
incompleta y solo se usa como caso de prueba de detección.

## Estado actual

| Fase | Entregable | Estado |
|---|---|---|
| 0 | `hp1-disc`: identificación PBP/BIN/CUE, ISO9660, `POTTER.DIR/DAT`, manifiesto | **implementado y validado** |
| 1 | Ghidra, mapa de funciones, PSY-Q, desensamblador y VM ASL | **parcial**: mapa, desensamblador y núcleo de VM; handlers y assets pendientes |
| 2 | Recompilación con PS1Recomp y bring-up del runtime | **PoC**: 1.515 funciones recompiladas; G1–G5 cerrados (WAD, carga, geometría, título/menú, input); escena 3D bloqueada |
| 3 | Runtime PS1 propio y primera escena caminable | diseñado, no implementado |

Hitos G1–G5 del bring-up:

- **G1** — el parser del WAD avanza de `XSPT` a `END `.
- **G2** — carga inicial completa de `T1I0M001.WAD`, `SKY.IMG`, `FORKLIGT.IMG`
  y `FLAG1.IMG` sin halts.
- **G3** — frame con geometría y texturas (la escena 3D de la intro).
- **G4** — frame visible de juego: título, selector ES/IT/PT, menú y prólogo.
- **G5** — input: el pad navega el menú y dispara «Empezar partida».

**Bloqueo actual:** tras cargar `T1L1M007.WAD` (Hogwarts), el estado 3 se
queda en la pantalla de carga; el frame handler del motor/VM no vuelve y el
fundido queda en `progress=0xEF`. Siguientes pasos y trazas en
[`docs/session-notes/2026-12-02-handoff.md`](hp1-native/docs/session-notes/2026-12-02-handoff.md).

La **copia original PAL sí es jugable en DuckStation** (BIOS `scph7502`); el
port no. Esa referencia se usa para validar la secuencia real de arranque
(logo → idioma → menú → casa de los Dursley → Hogwarts).

## Empezar

### 1. Requisitos

- Rust estable (probado con 1.100).
- Python 3.11+ (los scripts usan `tomllib`).
- Para el PoC: C++20, CMake ≥ 3.24 y las dependencias de PS1Recomp.
- Opcional: Godot 4.7+ para el inspector de VRAM.
- Una copia legal del juego. **El port no necesita BIOS**: el runtime usa HLE.

### 2. Herramientas de disco

```bash
cd hp1-native
cargo test
cargo run -p hp1-disc -- identify "../Harry Potter and the Philosopher's Stone (Europe) (Es,It,Pt).cue"
cargo run -p hp1-disc -- verify   "../Harry Potter and the Philosopher's Stone (Europe) (Es,It,Pt).cue"

# Extrae SLES_036.63, EURO2.GAM, POTTER.DIR/DAT y el resto de archivos
cargo run -p hp1-disc -- extract "../Harry Potter and the Philosopher's Stone (Europe) (Es,It,Pt).cue" \
  --out local/extracted --what files

# Extrae los 202 miembros del archivo
cargo run -p hp1-disc -- extract "../Harry Potter and the Philosopher's Stone (Europe) (Es,It,Pt).cue" \
  --out local/extracted --what archive
```

`extract` escribe solo dentro de `--out`, rechaza rutas con `..` o separadores
y valida todos los offsets. Nunca ejecuta código del juego.

### 3. Runtime del PoC (PS1Recomp)

```bash
cd hp1-native

# 1) Clonar el recompilador y aplicar el parche del proyecto
git clone https://github.com/PS1Recomp/ps1-recomp local/vendor/ps1-recomp
cd local/vendor/ps1-recomp
git checkout 49c4a51
git submodule update --init --recursive
git apply ../../../patches/ps1recomp/hp1-runtime.patch

# 2) Compilar el analizador y el recompilador
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release -DPS1RECOMP_BUILD_TESTS=OFF
cmake --build build -j8 --target ps1Analyzer ps1Recomp

# 3) Volver y construir el recomp + runtime
cd ../../..
./ps1recomp/build_loader.sh

# 4) Ejecutar el título/menú
HP1_SKIP_CDINIT=1 HP1_PRELOAD_OVERLAY_DIR=1 HP1_FORCE_AUDIO_CONSUME=1 \
HP1_RING_FILL=1 HP1_MOVIE_ZERO_LBA=241521 HP1_TICK_TIMER=1 HP1_PAD_BRIDGE=1 \
PS1_DISPATCH_PERMISSIVE=1 \
  local/vendor/ps1-recomp/build/ps1Runtime/ps1Runtime \
  --config ps1recomp/hp1_runtime_loader.toml
```

Las rutas de los TOML son relativas a `hp1-native/` (el CWD del runtime). La
receta completa, el parche y todas las variables de entorno están en
[`hp1-native/ps1recomp/README.md`](hp1-native/ps1recomp/README.md) y
[`hp1-native/patches/ps1recomp/README.md`](hp1-native/patches/ps1recomp/README.md).

### 4. Inspector de VRAM (Godot)

```bash
# Desde la raíz del repositorio
godot --headless --path hp1-godot \
  -s tools/vram_report.gd -- <directorio-con-PPM>
```

El runtime escribe PPM de 1024×512 con `PS1_VRAM_DUMP_PATH`/`PS1_SHOT_EVERY`.
El informe muestra `nonblack`, `luma` y `diff` por página de display para
detectar frames negros, congelados o animados.

## Documentación

| Documento | Qué contiene |
|---|---|
| [`hp1-native/README.md`](hp1-native/README.md) | Estado, requisitos, estructura y política de datos. |
| [`hp1-native/GOAL.md`](hp1-native/GOAL.md) | Objetivo G1–G6, evidencia del bring-up y decisiones de workaround. |
| [`hp1-native/docs/architecture/scope.md`](hp1-native/docs/architecture/scope.md) | Alcance, metas y anti-metas. |
| [`hp1-native/docs/architecture/overview.md`](hp1-native/docs/architecture/overview.md) | Arquitectura por capas. |
| [`hp1-native/docs/architecture/ps1recomp-poc.md`](hp1-native/docs/architecture/ps1recomp-poc.md) | PoC de recompilación y bitácora técnica. |
| [`hp1-native/docs/compatibility/status.md`](hp1-native/docs/compatibility/status.md) | Matriz de compatibilidad por subsistema y versión. |
| [`hp1-native/docs/versions/sles-03663.md`](hp1-native/docs/versions/sles-03663.md) | Hashes, cabeceras y datos de la copia PAL. |
| [`hp1-native/docs/formats/`](hp1-native/docs/formats/) | PBP, ISO9660/PS1, `POTTER.DAT/DIR` y WAD. |
| [`hp1-native/docs/adr/`](hp1-native/docs/adr/) | Decisiones de arquitectura (estrategia, recompilador, IP). |
| [`hp1-native/docs/session-notes/`](hp1-native/docs/session-notes/) | Handoffs de cada sesión de trabajo. |
| [`hp1-native/ps1recomp/README.md`](hp1-native/ps1recomp/README.md) | Receta reproducible y variables del runtime. |
| [`hp1-godot/README.md`](hp1-godot/README.md) | Inspector de VRAM y flujo con el runtime. |

## Cómo funciona (resumen)

```
copia legal del usuario
        │  hp1-disc (Rust, solo lectura)
        ▼
local/extracted/  ──>  ps1Analyzer / ps1Recomp (PS1Recomp + parche HP1)
                              │
                              ▼
                    C++ recompilado (local, no se publica)
                              │
                              ▼
              ps1Runtime (PS1Recomp + HLE de BIOS/PSY-Q/SDL)
                              │
                              ├── GPU: VRAM, OT, primitivas, texturas
                              ├── CD-ROM: ISO9660, POTTER.DAT/DIR, WAD
                              ├── SPU, MDEC, timers, DMA, pad
                              └── VM ASL del motor (scripts del juego)
                              │
                              ▼
                    ventana SDL / volcados PPM
                              │
                              ▼
                    hp1-godot: informe de frames
```

El proyecto separa tres cosas para no mezclar procedencia: **código propio**
(Rust/C++/docs), **código de terceros** (PS1Recomp parcheado, GPL-3.0) y
**datos del usuario** (`local/`, nunca versionados).

## Roadmap

1. Desbloquear el frame handler del estado 3 y entrar en el hall de Hogwarts.
2. Validar la escena contra las capturas de DuckStation.
3. Completar los handlers de la VM ASL y los assets (WAD, modelos, texturas).
4. Validar audio (SPU/CD-XA) y guardado de PC.
5. Modo fiel y, después, modo mejorado (resolución/widescreen).

El orden detallado por dependencias está en
[`hp1-native/docs/backlog.md`](hp1-native/docs/backlog.md).

## Licencia

Código propio: **GPL-3.0-or-later** (ver [`LICENSE`](LICENSE)). El parche de
PS1Recomp deriva de un proyecto GPL-3.0 y conserva esa licencia. El addon de
Godot AI incluido en `hp1-godot/addons/` es MIT y conserva su aviso. Los
detalles y la procedencia de cada dependencia están en
[`hp1-native/LICENSES/`](hp1-native/LICENSES/).

Este proyecto no distribuye ni contiene datos del juego. Úsalo únicamente con
una copia que poseas legalmente.
