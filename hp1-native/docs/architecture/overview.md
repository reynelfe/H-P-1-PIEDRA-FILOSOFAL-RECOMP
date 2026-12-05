# Arquitectura por capas

## Vista general

```
┌──────────────────────────────────────────────────────────────────┐
│  Aplicación nativa (C++20)                                        │
│  ┌────────────────┐  ┌────────────────┐  ┌────────────────────┐  │
│  │  Game logic    │  │  Runtime PS1   │  │  Plataforma        │  │
│  │  recompilada + │  │  GPU/GTE/SPU   │  │  SDL3 + SDL_GPU    │  │
│  │  reimplementada│  │  CD-ROM/DMA    │  │  audio/entrada     │  │
│  └────────────────┘  └────────────────┘  └────────────────────┘  │
│            │                   │                    │              │
│            └─────────┬─────────┴──────────┬─────────┘              │
│                      │                    │                        │
│              ┌───────▼────────┐   ┌───────▼────────┐               │
│              │  PSY-Q HLE     │   │  ASL VM        │               │
│              └────────────────┘   └────────────────┘               │
└──────────────────────────────────────────────────────────────────┘
              ▲                                   ▲
              │ código generado                   │ datos del usuario
┌─────────────┴─────────────┐           ┌─────────┴──────────────┐
│ generated/recomp/         │           │ local/extracted/       │
│ (nunca se edita a mano)   │           │ (nunca se publica)     │
└───────────────────────────┘           └────────────────────────┘
              ▲                                   ▲
┌─────────────┴─────────────┐           ┌─────────┴──────────────┐
│ tools/ (Rust)             │           │ copia original         │
│ identificación/extracción │──────────▶│ PBP / BIN+CUE          │
└───────────────────────────┘           └────────────────────────┘
```

## Capas y responsabilidades

### 1. Herramientas (Rust, `tools/`)

- `hp1-disc`: identifica la fuente, valida hashes, lee PBP/BIN/CUE, recorre
  ISO9660, parsea `POTTER.DIR`/`POTTER.DAT` y genera el manifiesto.
- `hp1-asl`: decodifica, desensambla y ejecuta (núcleo de VM) scripts ASL;
  los handlers del juego se añaden en fase 2.
- `hp1-assets` (fase 1): WAD, modelos, texturas, animaciones, audio.
- `hp1-symbols` (fase 1): importa/exporta símbolos de Ghidra.
- `hp1-trace` (fase 2): captura y comparación de trazas.
- `hp1-inspect` (fase 1): inspector interactivo/CLI de recursos.

Regla: Rust no ejecuta código del juego; solo lee, valida, transforma y
documenta. Los parsers son seguros ante entradas malformadas y no escriben
fuera del directorio de salida.

### 2. Código generado (`generated/`)

- `generated/recomp/`: salida del recompilador MIPS → C++.
- `generated/symbols/`: tablas de símbolos, funciones y direcciones.
- Se regenera desde el ejecutable del usuario y la configuración del
  proyecto. Nunca se edita a mano.
- Se compila como librería separada y se enlaza con el runtime.

### 3. Runtime PS1 (`runtime/psx/`)

- `cpu/`: R3000A, excepciones, delay slots, cop0.
- `gte/`: registros, comandos, saturación, punto fijo.
- `gpu/`: máquina de estados, VRAM 1 MiB, primitivas, CLUT, dithering,
  ordenamiento, rasterizador de referencia.
- `spu/`: 24 voces ADPCM, reverb, mezcla, temporización.
- `cdrom/`: sectores, XA, CD-DA, comandos, IRQ.
- `dma/`, `timers/`, `mdec/`: periféricos.
- `psyq/`: HLE de VSync, DrawSync, DrawOTag, Pad, archivos, heap y eventos.

El runtime es determinista y seek-safe: la misma entrada produce el mismo
estado. La presentación (SDL_GPU) está separada del rasterizador.

### 4. Lógica del juego (`runtime/game/`)

- `actors/`, `animation/`, `camera/`, `collision/`, `scenes/`, `ui/`, `asl/`.
- Primero se usan las funciones recompiladas; cuando una función no es
  viable, se reimplementa con evidencia y se marca `reimplemented`.
- Cada módulo declara su procedencia: `recompiled`, `reimplemented`,
  `hle`, `stub` (con issue y traza) o `unknown`.

### 5. Plataforma (`runtime/platform/`)

- SDL3: ventana, entrada, gamepad, audio, archivos.
- SDL_GPU: presentación del framebuffer (Vulkan/Metal/D3D12/OpenGL).
- Interfaz `Renderer` para poder cambiar a bgfx si hace falta.
- Modo fiel: 320×240 (NTSC) / 320×256 (PAL), aspect ratio original, dithering,
  filtrado nearest, sin corrección de perspectiva.
- Modo mejorado: escala entera o resolución interna mayor, widescreen
  opcional, filtrado configurable, paquetes de texturas externos.

## Flujo de datos

```
copia original
   │  hp1-disc identify (solo lectura, hashes)
   ▼
manifiesto.json ──▶ validación de versión ──▶ local/manifest/
   │  hp1-disc extract
   ▼
local/extracted/{SLUS_014.15, US.GAM, POTTER.DIR, POTTER.DAT, ...}
   │  hp1-assets (fase 1)
   ▼
local/assets/{wad, models, textures, audio, scripts}
   │  runtime
   ▼
aplicación nativa
```

## Separación obligatoria

| Directorio | Contenido | ¿Se publica? |
|------------|-----------|--------------|
| `tools/` | código propio Rust | sí |
| `runtime/` | código propio C++ | sí |
| `generated/` | código generado (sin datos) | sí, si es reproducible |
| `local/` | manifiestos y datos del usuario | no |
| `extracted/` | archivos del juego | no |
| `generated-assets/` | assets convertidos | no |
| `traces-private/` | trazas y volcados | no |
| `bios/` | BIOS (no se usa por defecto) | no |

## Decisiones pendientes

- Recompilador final: ver ADR-0002 (PoC antes de decidir).
- Backend gráfico definitivo: SDL_GPU ahora; bgfx si aparece una necesidad
  concreta (ver ADR-0004).
- Licencia final del código propio: GPL-3.0-or-later propuesta; revisar si se
  integra código GPLv3 de PS1Recomp o PolyForm NC de psxrecomp.
