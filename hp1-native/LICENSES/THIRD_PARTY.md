# Dependencias y procedencia

Revisado: 2026-12-05. Las licencias se copian literalmente en los avisos de
cada dependencia cuando se distribuye un binario.

## Componentes incluidos en este repositorio

| Componente | Licencia | Ubicación |
|---|---|---|
| Godot AI (addon Godot 4.4.2) | MIT | `hp1-godot/addons/godot_ai/` (conserva su `LICENSE`) |
| PS1Recomp — parche de runtime HP1 | GPL-3.0 | `hp1-native/patches/ps1recomp/` (texto del parche; no se redistribuye el árbol completo) |

## Dependencias Rust de `hp1-disc`

| Crate | Licencia | Uso |
|---|---|---|
| `clap` | MIT OR Apache-2.0 | CLI |
| `serde` / `serde_json` | MIT OR Apache-2.0 | manifiesto |
| `thiserror` | MIT OR Apache-2.0 | errores |
| `tracing` / `tracing-subscriber` | MIT | diagnóstico |
| `sha2` | MIT OR Apache-2.0 | SHA-256 |
| `sha1` | MIT OR Apache-2.0 | checksums de bloque PSISOIMG |
| `hex` | MIT OR Apache-2.0 | representación de hashes |
| `flate2` | MIT OR Apache-2.0 | deflate crudo (PBP) |
| `tempfile` (dev) | MIT OR Apache-2.0 | pruebas |
| `proptest` (dev) | MIT OR Apache-2.0 | pruebas de propiedades |
| `insta` (dev) | Apache-2.0 | snapshots del manifiesto |

## Herramientas de análisis (no se redistribuyen)

| Proyecto | Licencia | Uso en este proyecto |
|---|---|---|
| `lab313ru/ghidra_psx_ldr` | **sin licencia** | herramienta local de Ghidra; no se copia código |
| `RevEngAI/plugin-ghidra` | GPL-3.0 | opcional, opt-in; no se envían datos por defecto |
| PCSX-Redux | GPL-2.0 (con componentes MIT; ver su LICENSE) | herramienta local de trazas; no se enlaza ni se copia |
| DuckStation | CC BY-NC-ND 4.0 | referencia visual; no se enlaza, no se deriva, no se redistribuye |
| Ghidra | Apache-2.0 | análisis estático |
| RenderDoc | MIT | análisis de render |
| Tracy | BSD-3-Clause | perfilado |
| FFmpeg | LGPL/GPL según build | comparación de vídeo/audio |

## Proyectos de referencia (sin copiar código)

| Proyecto | Licencia | Qué se toma |
|---|---|---|
| `PS1Recomp/ps1-recomp` | GPL-3.0 | arquitectura y criterios; código solo si se adopta (ADR-0002) |
| `RetroPortingToolKit/psxrecomp` | PolyForm Noncommercial 1.0.0 | comparación; no se integra en un binario GPLv3 |
| `wericool/hp1-ps1-reverse-notes` | sin licencia | hipótesis y nombres; direcciones se verifican |
| `OverSurge/PS1-Argonaut-Reverse` | MIT | documentación de formatos (con aviso si se reutiliza) |
| `Argonaut-PS1-Reverse/hp1` | sin licencia | solo lectura documental |
| `Argonaut-PS1-Reverse/Stratigise` | GPL-2.0 | referencia ASL; no se mezcla sin revisar |
| `Fhoughton/hagrid` | sin licencia | **no se copia**; el formato se documenta de forma independiente |

## Regla

Si una dependencia no tiene licencia explícita, **no se copia código**. Se
puede leer para entender un formato y escribir una implementación propia con
pruebas. La procedencia de cualquier fragmento de terceros se registra aquí
con URL y commit antes de mezclarlo.
