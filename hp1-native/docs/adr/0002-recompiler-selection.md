# ADR-0002: Selección del recompilador estático PS1

- **Estado:** propuesto (decisión provisional; se cierra tras el PoC)
- **Fecha:** 2026-11-15

## Contexto

Se evaluaron los dos proyectos indicados. Ambos son de 2026, ambos traducen
MIPS R3000A a C/C++ y ambos están en desarrollo activo. Ninguno tiene soporte
específico para HP1. La comparación se basa en el código, el README, la
licencia y la actividad observada el 2026-11-15, no en una prueba de
recompilación del juego (esa prueba es el objetivo del PoC).

| Criterio | PS1Recomp/ps1-recomp | RetroPortingToolKit/psxrecomp |
|---|---|---|
| Licencia | **GPL-3.0** | **PolyForm Noncommercial 1.0.0** (+ permisos adicionales para donaciones/publicidad, sin venta) |
| Lenguaje | C++20 | C |
| Actividad | creado 2026-02; push 2026-11-15; 26★, 3 forks | creado 2026-03; push 2026-11-15; 418★, 118 forks |
| Madurez | joven, suite propia (analyzer/recomp/runtime/interface/test) | beta, ecosistema con varios juegos y proyectos |
| Overlays | "overlay handler" en el emisor | captura, compila y cachea overlays; fallback a intérprete |
| PSY-Q | firmas y HLE (VSync, DrawSync, DrawOTag…) | runtime compartido + HLE de BIOS/PSY-Q |
| GPU/GTE | rasterizador software + OpenGL; GTE en el emisor | runtime PS1 con GPU/GTE |
| SPU/CD-ROM | SPU SDL2, CD-ROM ISO9660/CUE/BIN | runtime con CD-ROM, XDA, CHD, OpenBIOS |
| BIOS | HLE | OpenBIOS incluido por defecto; BIOS retail opcional |
| Depuración | GoogleTest, GUI ImGui, MCP/Redux | tests, `accuracy/`, herramientas CLI, docs extensas |
| Integración | C++20, CMake, GPLv3 | C, CMake, Python CLI; licencia NC |
| Portabilidad | Windows/Linux (SDL2/OpenGL) | Windows/Linux/macOS (documentado) |
| Riesgo legal | copyleft: el proyecto completo debe ser GPLv3-compatible | NC: impide uso comercial; incompatible con GPLv3 en un binario combinado |

## Evidencia consultada

- `PS1Recomp/ps1-recomp`: README (arquitectura, `ps1Analyzer`, `ps1Recomp`,
  `ps1Runtime`, `ps1Test`), `LICENSE` (GPLv3).
- `RetroPortingToolKit/psxrecomp`: README (beta, overlays, OpenBIOS,
  proyectos por juego), `LICENSE` (PolyForm NC 1.0.0), `PERMISSIONS.md`,
  `THIRD_PARTY_ATTRIBUTION.md`.
- `wericool/hp1-ps1-reverse-notes`: notas PAL (`EURO1.GAM`, 561 funciones,
  ASL, PSY-Q). Sin licencia; **no se copia código**, solo se citan hallazgos.
- `Fhoughton/hagrid`: extractor DAT/DIR en Rust, **sin licencia**. No se usa
  como base; el formato se documenta de forma independiente.
- `OverSurge/PS1-Argonaut-Reverse`: MIT; documentación de formatos.
- `lab313ru/ghidra_psx_ldr`: sin licencia; se usa como herramienta local, no
  se redistribuye.

## Decisión provisional

1. **No adoptar ninguno como dependencia todavía.** Primero se construye un
   PoC reproducible con un conjunto pequeño de funciones de `US.GAM`
   (aritmética, GTE, un callback de VSync y una función con acceso a memoria
   global) y se puntúan ambos.
2. **PS1Recomp es el candidato principal para el PoC** porque su licencia
   GPLv3 es compatible con la del proyecto, su emisor C++20 se integra
   directamente con el runtime y su suite de tests permite comparar
   instrucciones. Se compila y se prueba en una rama aislada.
3. **psxrecomp se evalúa como referencia y banco de pruebas**, no como
   dependencia distribuida, salvo que el proyecto se declare no comercial y
   se acepten sus términos. Su madurez y su soporte de overlays son
   superiores; si el PoC demuestra que PS1Recomp no puede con los overlays de
   HP1, se revisa esta decisión.
4. Ninguna decisión se cierra sin: (a) compilar ambos, (b) recompilar al menos
   10 funciones, (c) comparar registros/memoria contra el original en
   PCSX-Redux, (d) medir tiempo de build y de ejecución, (e) revisar licencia
   con el responsable del proyecto.

## Criterios de aceptación del PoC

| Métrica | Umbral |
|---|---|
| Funciones recompiladas | ≥ 10, incluyendo una con GTE y una con callback |
| Equivalencia de registros | 100 % en las funciones puras |
| Equivalencia de memoria | 100 % en las regiones declaradas |
| Overlay cargado | sí, al menos uno |
| Build reproducible | sí, con el mismo commit y el mismo ejecutable |
| Fallos silenciosos | 0 (todo fallo debe ser detectable) |
| Licencia compatible | sí para el binario distribuido |

## Evidencia inicial del PoC (2026-11-15)

PS1Recomp se compiló con CMake 4.5 y se ejecutó sobre `EURO2.GAM`:

| Paso | Resultado |
|---|---|
| `ps1Analyzer` | 1.556 funciones (1.453 juego, 103 PSY-Q, 25 stubs, 8 passthroughs) |
| `ps1Recomp` | 1.515 funciones → 5,8 MB de C++ en 0,07 s |
| `ps1Runtime` con el C++ generado | compila y enlaza |
| Primer arranque | `recomp_dispatch` fatal en `0x5BE74` (interno de `sprintf`) |
| Tras `--add-func 0x5BE74` | siguiente no emitido: `0x5B814` |
| Tras `--add-func 0x5B814` | siguiente no emitido: `0x5BFF8` |
| Loader + overlay | GPU init; loader real con anillo CD de 16 sectores y callbacks; se queda en el file system (`0x83142` sin cargar); VRAM pendiente |
| Estado | bring-up; no hay frame válido todavía; bloqueante CD/loader |

El runtime incluye un modo `PS1_DISPATCH_PERMISSIVE=1` que registra los calls
no emitidos en vez de abortar; se usa para inventariar funciones que el
analizador no marcó. Cada una se añade con `--add-func`, se recompila y se
vuelve a probar. Detalle:
[`docs/architecture/ps1recomp-poc.md`](../architecture/ps1recomp-poc.md).

psxrecomp **no se ha compilado todavía**; su evaluación cuantitativa sigue
pendiente. La decisión final no se toma hasta completar el PoC y comparar
ambos, según los criterios de arriba.

La evidencia actual favorece a psxrecomp en el eje **CD/overlays**: su README
documenta soporte de overlays, multi-track y OpenBIOS, mientras que el camino
de overlays de PS1Recomp necesitó parches locales y su CD HLE no completó el
init del loader de HP1. No se cambia la decisión sin medirlo.

## Consecuencias

- El repositorio no incluye código de ninguno de los dos hasta que se cierre
  la decisión.
- El PoC vive en `tests/recomp-poc/` (a crear) con instrucciones y resultados.
- Si se elige PS1Recomp, el proyecto completo se distribuye bajo GPLv3.
- Si se elige psxrecomp, el proyecto se distribuye bajo PolyForm NC y se
  renuncia a uso comercial; se documenta explícitamente.
- La comparación se repetirá si alguno cambia de licencia o de arquitectura.
