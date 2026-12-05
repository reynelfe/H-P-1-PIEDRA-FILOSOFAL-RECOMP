# Alcance del proyecto

## Misión

Ejecutar la lógica, los datos y el comportamiento de *Harry Potter and the
Philosopher's Stone* (PS1, Argonaut) como una aplicación nativa de Windows y
Linux, a partir de la copia legal del usuario, sin emulador genérico y sin
distribuir contenido protegido.

## Qué significa "port" aquí

No es un emulador configurado. Es un proyecto de portabilidad con tres capas:

1. **Preservación funcional:** código MIPS R3000A recompilado estáticamente a
   C++ cuando sea viable, con un runtime que reproduce GPU, GTE, SPU, CD-ROM,
   DMA, timers, VSync y las llamadas PSY-Q.
2. **Reimplementación documentada:** subsistemas donde la recompilación no
   aporta (VM ASL, carga de escenarios, cámara, colisiones, UI) se
   reimplementan a partir de evidencia y se validan contra el original.
3. **Modernización progresiva:** cada subsistema puede sustituirse por un
   equivalente moderno (entrada, audio, render, guardado) sin cambiar la
   lógica del juego. Cada sustitución es reversible y comparable.

## Metas

- Identificar la edición, región, serial, ejecutable y hashes de la copia.
- Extraer localmente `POTTER.DAT` y `POTTER.DIR` y validar su estructura.
- Reproducir fielmente punto fijo, GTE, ordenamiento de primitivas, VRAM,
  CLUT, modos de transparencia, dithering y temporización PAL/NTSC.
- Ofrecer modo **fiel** (resolución y comportamiento originales) y modo
  **mejorado** (resolución, widescreen, filtrado, texturas externas) sin que
  el modo mejorado altere la lógica.
- Documentar cada función traducida: dirección, evidencia, confianza,
  diferencias conocidas y prueba.
- Mantener el proyecto construible, probado y reproducible en CI.

## No metas (fase 0–2)

- No ejecutar el juego todavía.
- No incluir BIOS, `KEYS.BIN`, ejecutables, WAD, texturas, audio ni vídeo.
- No prometer paridad 1:1 sin pruebas diferenciales.
- No desbloquear FPS ni cambiar la física "porque se ve mejor".
- No usar servicios externos que reciban código o datos del juego por defecto.

## Anti-metas (fallo aunque compile)

- Un stub que devuelve éxito y oculta una función desconocida.
- Un port que "se ve bien" pero altera colisiones, cámara o scripts.
- Un repositorio que necesita el juego para compilar la herramienta de
  identificación.
- Un manifiesto que mezcla datos del usuario con datos publicados.
- Una decisión de recompilador tomada sin PoC medible.

## Restricciones duras

- La copia del usuario es la única fuente de recursos.
- Nada de rutas absolutas en configuración o manifiestos publicables.
- Todos los parsers tratan la entrada como no confiable.
- `unsafe` en Rust solo con invariantes documentados y pruebas.
- Código generado y código manual en directorios separados.
- Las diferencias PAL/NTSC se explicitan; no se asume que `EURO1.GAM` y
  `US.GAM` sean idénticos.

## Criterios de aceptación por componente

Un componente termina cuando: compila en CI, tiene pruebas (incluidos datos
sintéticos), no contiene assets, maneja errores, no añade warnings, pasa los
sanitizers aplicables, está documentado, es reproducible y, si traduce lógica,
tiene una comparación registrada contra el original.

## Fases

| Fase | Resultado verificable |
|------|-----------------------|
| 0 | `hp1-disc` identifica PBP/BIN/CUE, valida ISO9660, extrae DAT/DIR y genera manifiesto |
| 1 | Ghidra importa `US.GAM`, exporta símbolos y mapa de funciones; VM ASL con tests por opcode |
| 2 | PoC de recompilación de un conjunto pequeño de funciones + harness diferencial |
| 3 | Runtime PS1 + boot hasta el título + primera habitación caminable |
| 4 | Gameplay completo por escenas, audio y guardado |
| 5 | Modo mejorado, modding, empaquetado y compatibilidad multi-versión |
