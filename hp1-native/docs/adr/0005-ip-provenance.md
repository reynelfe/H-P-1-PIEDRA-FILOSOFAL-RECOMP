# ADR-0005: Propiedad intelectual, licencias y procedencia

- **Estado:** aceptado
- **Fecha:** 2026-11-15

## Principios

1. El repositorio **no contiene** ejecutables, WAD, DAT/DIR, texturas, audio,
   vídeo, BIOS, `KEYS.BIN`, saves ni capturas del juego. `bios/` está ignorado
   y solo se usa localmente como referencia de validación; no es dependencia
   del port.
2. El usuario aporta su copia legal; las herramientas la leen en solo lectura
   y escriben solo en directorios ignorados por Git.
3. No se presenta el proyecto como oficial ni se usa la marca para promocionar
   una copia del juego.
4. Los hashes se usan solo para identificar versiones; no se publican tablas
   que permitan reconstruir contenido.
5. No hay telemetría ni envío de datos del juego a servicios externos por
   defecto.

## Matriz de licencias (revisada 2026-11-15)

| Proyecto | Licencia | Uso permitido en este repo |
|---|---|---|
| PS1Recomp/ps1-recomp | GPL-3.0 | referenciar; si se integra, el proyecto completo pasa a GPLv3 |
| RetroPortingToolKit/psxrecomp | PolyForm Noncommercial 1.0.0 + permisos | **no** como dependencia de un binario GPLv3; solo referencia o proyecto separado no comercial |
| OverSurge/PS1-Argonaut-Reverse | MIT | se puede reutilizar con aviso de copyright |
| Argonaut-PS1-Reverse/hp1 | sin licencia | **no se copia**; solo lectura documental |
| Argonaut-PS1-Reverse/Stratigise | GPL-2.0 | referencia; no se mezcla con GPLv3 sin revisar compatibilidad |
| Fhoughton/hagrid | sin licencia | **no se copia**; el formato se documenta de forma independiente |
| lab313ru/ghidra_psx_ldr | sin licencia | herramienta local, no se redistribuye |
| RevEngAI/plugin-ghidra | GPL-3.0 | opcional y **opt-in**; no se envían datos por defecto |
| OpenBIOS (PCSX-Redux) | MIT | solo si se adopta en fase 3; no es la BIOS de Sony |
| SDL3 | Zlib | dependencia permitida |
| GoogleTest | BSD-3-Clause | pruebas |
| flate2/miniz_oxide | MIT/Apache-2.0/Zlib | herramienta Rust |

La licencia del código propio se propone **GPL-3.0-or-later** para mantener
compatibilidad con PS1Recomp si se adopta. Si finalmente no se usa ningún
componente GPLv3, se puede relicenciar (decisión del autor).

## Reglas de procedencia

- Cada archivo de código de terceros conserva su aviso y se registra en
  `LICENSES/THIRD_PARTY.md` con URL, commit y licencia.
- Los hallazgos de las notas PAL se citan como hipótesis; las direcciones se
  verifican contra `US.GAM` antes de usarlas.
- El código recompilado (`generated/recomp/`) se mantiene local por defecto:
  es un derivado del ejecutable del usuario y no se publica sin revisión.
- Las funciones traducidas llevan una ficha en `docs/functions/` con:
  dirección, versión, evidencia, confianza, diferencias y prueba.
- Un stub debe declarar `TODO(addr)`, emitir warning en runtime y tener issue.
- No se copia código de un repositorio sin licencia, aunque sea "solo un
  parser".

## Consecuencias

- El proyecto puede publicarse sin riesgo de distribuir el juego.
- La herramienta de extracción es útil incluso si el port nunca se completa.
- La decisión de licencia final se revisa cuando se cierre ADR-0002.
- Cualquier uso comercial de psxrecomp requiere permiso separado; no se asume.

## Aviso legal

Este documento no es asesoría jurídica. La distribución del proyecto y la
interoperabilidad con el juego pueden tener implicaciones distintas según la
jurisdicción. Consúltese a un profesional antes de publicar binarios o
paquetes que incluyan componentes de terceros.
