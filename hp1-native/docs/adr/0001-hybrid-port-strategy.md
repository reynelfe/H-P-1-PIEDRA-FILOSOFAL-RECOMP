# ADR-0001: Estrategia híbrida de portabilidad

- **Estado:** aceptado
- **Fecha:** 2026-11-15
- **Contexto:** port de HP1 PS1 (SLUS-01415) a Windows/Linux.

## Contexto

El juego es un PS-X EXE pequeño (`SLUS_014.15`, 56 KiB) que carga un
ejecutable principal (`US.GAM`, 432 KiB, PS-X EXE en `0x80010000`, entrada
`0x5b2c8`, texto `0x10000..0x79000`) y un archivo de datos de 492 MB
(`POTTER.DAT`). La lógica de gameplay, la VM ASL y los recursos viven en
`US.GAM` y los WAD. No existe código fuente.

Hay tres caminos realistas:

### A. Recompilación estática total

Traducir todo el MIPS a C++ y ejecutarlo sobre un runtime PS1 completo.

- **Ventaja:** fidelidad estructural; el código original manda.
- **Riesgo:** los recompiladores PS1 son jóvenes (2026), el juego carga
  overlays y usa PSY-Q/GTE de forma intensiva; un fallo de traducción puede
  ser invisible hasta una escena tardía.
- **Coste:** alto, pero acotado por herramienta.

### B. Híbrido: recompilación + runtime + reimplementación progresiva

Recompilar el ejecutable y los overlays; usar un runtime PS1 para GPU, GTE,
SPU, CD-ROM, DMA, timers y PSY-Q; reimplementar solo lo que no sea viable
(VM ASL, carga de escenarios, cámara, UI) con validación diferencial.

- **Ventaja:** permite boot y escena caminable pronto; cada sustitución es
  reversible; el comportamiento original sigue siendo la referencia.
- **Riesgo:** dos fuentes de verdad (recompilado vs reimplementado) si no se
  disciplina la validación.
- **Coste:** medio; se puede entregar por hitos.

### C. Reimplementación total del motor

Escribir un motor nuevo que lea los WAD y reproduzca el juego.

- **Ventaja:** código moderno y limpio.
- **Riesgo:** se pierden físicas, cámara, scripts y detalles de temporización;
  es el camino más largo para llegar a "se siente igual".
- **Coste:** muy alto y con riesgo de fidelidad bajo.

## Decisión

**B.** El proyecto adopta una estrategia híbrida:

1. La referencia funcional es el ejecutable original ejecutado en un runtime
   PS1 determinista (recompilado o, si hace falta, interpretado).
2. La lógica de gameplay se recompila estáticamente a C++ cuando la
   herramienta lo permita; si no, se reimplementa con evidencia y prueba.
3. Los subsistemas de plataforma (ventana, entrada, audio, guardado) se
   sustituyen por equivalentes modernos detrás de interfaces, sin cambiar la
   lógica.
4. La VM ASL se implementa como intérprete de referencia desde el principio:
   es bytecode, no código MIPS, y es el punto donde más fácil se pierde
   fidelidad.

## Consecuencias

- Se necesita un harness diferencial desde la fase 2, no al final.
- Cada módulo debe declarar procedencia y estado (`recompiled`,
  `reimplemented`, `hle`, `stub`).
- El modo mejorado no puede tocar lógica; solo presentación y opciones
  explícitas.
- La decisión de recompilador queda en ADR-0002 y puede cambiar tras el PoC.

## Alternativas descartadas

- **A puro:** demasiado riesgo de bloqueo por un único fallo de traducción y
  sin plan de sustitución.
- **C puro:** no garantiza fidelidad y alarga el primer hito jugable.
