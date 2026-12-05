# Runtime nativo (fase 3)

En fase 0 este directorio solo contiene un esqueleto CMake y una función de
versión. **Todavía no hay runtime jugable.** Cualquier afirmación en contra es
un error.

## Estructura prevista

```
runtime/
├── core/          arranque, logging, configuración, rutas
├── psx/
│   ├── cpu/       R3000A, cop0, excepciones, delay slots
│   ├── gte/       cop2, punto fijo, saturación
│   ├── gpu/       VRAM, OT, primitivas, rasterizador de referencia
│   ├── spu/       24 voces ADPCM, reverb, mezcla
│   ├── cdrom/     sectores, XA, CD-DA, IRQ
│   ├── dma/
│   ├── timers/
│   └── psyq/      HLE de VSync, DrawSync, DrawOTag, Pad, archivos
├── platform/
│   ├── sdl/       ventana, entrada, audio
│   ├── audio/
│   └── renderer/  SDL_GPU; interfaz para bgfx
└── game/
    ├── actors/
    ├── animation/
    ├── camera/
    ├── collision/
    ├── scenes/
    ├── ui/
    └── asl/
```

## Reglas

- Nada de datos del juego en este directorio ni en el repositorio.
- El rasterizador PS1 de referencia es determinista; la GPU moderna solo
  presenta.
- `generated/` se compila aparte y no se edita a mano.
- Cada subsistema declara su procedencia y su estado en
  `docs/compatibility/status.md`.
- ASan+UBSan en debug; TSan solo en módulos con hilos.

## Build (cuando exista runtime)

```bash
cmake --preset linux-debug
cmake --build --preset linux-debug
```
