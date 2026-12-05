# Informe de viabilidad (fase 0)

## Veredicto corto

El port es **viable pero grande**. La parte más valiosa ya existe: el motor
está documentado a nivel de funciones, opcodes ASL y hooks PSY-Q por las notas
PAL, y los recompiladores PS1 de 2026 permiten atacar el ejecutable. El mayor
riesgo no es técnico sino de **copia completa** y de **fidelidad de la VM
ASL**.

## Lo que ayuda

1. **Ejecutable principal pequeño y localizable.** `US.GAM` es un PS-X EXE de
   432 KiB con entry `0x5b2c8`, texto en `0x10000..0x79000`. No es un binario
   gigante con overlays por todas partes; el cargador `SLUS_014.15` es de
   56 KiB.
2. **Formato de datos simple.** `POTTER.DIR` es una tabla de 202 entradas de
   20 bytes; `POTTER.DAT` es plano. La extracción no requiere cifrado.
3. **Notas de ingeniería inversa.** 561 funciones, 359 opcodes ASL, tabla
   PSY-Q y mapa de hooks PAL. Aunque las direcciones no se reutilicen, el
   modelo mental del motor ahorra semanas.
4. **Recompiladores activos.** PS1Recomp (GPLv3, C++20) y psxrecomp (PolyForm
   NC, C) están vivos y con runtimes funcionales.
5. **Argonaut es un motor conocido.** OverSurge (MIT) documenta WAD, modelos y
   texturas de HP1/Croc 2.

## Lo que complica

1. **La copia NTSC-U histórica estaba incompleta, pero ya hay una fuente
   completa.** El BIN/CUE PAL `SLES-03663` tiene 260.519/260.519 sectores y
   202/202 miembros. El bloqueante #1 está resuelto para PAL; si se quiere
   validar NTSC-U, hace falta otra copia íntegra.
2. **Recompiladores jóvenes.** Ambos nacieron en 2026. Ninguno tiene HP1
   probado. El soporte de overlays y PSY-Q es el punto crítico; hay que medirlo
   con un PoC, no con el README.
3. **VM ASL.** 359 opcodes, con comportamientos dependientes de actores,
   triggers y bits de progreso. Es el componente donde una reimplementación
   "razonable" se aleja más del original. Debe ser intérprete de referencia y
   compararse opcode a opcode.
4. **Temporización.** PS1 depende de VSync, CD-ROM, SPU y DMA. Un port que
   "va a 60 fps" pero no reproduce la temporización de scripts se siente mal.
5. **PAL vs NTSC y variantes PAL.** Las notas describen `EURO1.GAM`
   (`SLES-03662`); la copia primaria es `EURO2.GAM` (`SLES-03663`, Es/It/Pt).
   Las direcciones cambian. No se puede copiar y pegar.
6. **Licencias.** psxrecomp es no comercial; PS1Recomp es GPLv3. La elección
   condiciona la distribución.

## Estimación cualitativa

| Hito | Esfuerzo | Riesgo |
|---|---|---|
| Fase 0 (herramientas de disco) | bajo | bajo |
| Fase 1 (Ghidra, formatos, ASL) | medio | medio |
| Fase 2 (PoC recompilación) | medio | alto |
| Fase 3 (runtime + título + primera sala) | alto | alto |
| Fase 4 (juego completo) | muy alto | muy alto |
| Fase 5 (modo mejorado) | medio | medio |

No se dan fechas en horas porque dependen de la copia completa, del
recompilador elegido y de la calidad de las trazas. Cualquier estimación
numérica ahora sería inventada.

## Recomendación

1. **Usar la copia completa PAL `SLES-03663`** como fuente primaria; ejecutar
   `hp1-disc verify` y archivar el manifiesto.
2. Si se quiere cubrir NTSC-U, conseguir una copia íntegra de SLUS-01415.
3. Hacer el PoC de recompilación con 10 funciones de `EURO2.GAM` **antes** de
   escribir runtime propio.
4. En paralelo, implementar el desensamblador y el intérprete ASL: es trabajo
   acotado, verificable y necesario en cualquier estrategia.
5. No prometer "port completo" hasta que la primera escena caminable pase las
   pruebas diferenciales.

## Qué haría fracasar el proyecto

- Empezar por el renderizador moderno y dejar la VM ASL para el final.
- Aceptar pseudocódigo de Ghidra sin revisar ensamblador.
- Cambiar punto fijo por float "porque es más limpio".
- Declarar compatibilidad sin trazas.
- Depender de una copia incompleta.
