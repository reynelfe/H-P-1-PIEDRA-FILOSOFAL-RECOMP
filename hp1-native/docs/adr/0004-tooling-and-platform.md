# ADR-0004: Lenguajes, plataforma y herramientas

- **Estado:** aceptado (revisable)
- **Fecha:** 2026-11-15

## Contexto

El proyecto mezcla parsers de datos no confiables (Rust), código generado y
runtime de bajo nivel (C++), y presentación multiplataforma. Hay que fijar
herramientas sin encerrar el proyecto en un backend.

## Decisión

### Rust (herramientas)

- Rust estable, edición 2021, `rustfmt` + `clippy` con `-D warnings`.
- `clap` para CLI, `serde`/`serde_json` para manifiestos, `thiserror` para
  errores, `tracing` para diagnóstico, `sha2`/`sha1` para hashes, `flate2`
  (backend Rust) para deflate.
- `proptest` para parsers y `insta` para snapshots del manifiesto.
- Parsers binarios manuales con comprobaciones `checked`. Se evaluaron
  `binrw`/`deku` y se descartaron para PBP/ISO/DIR porque son formatos
  pequeños y el control explícito de límites y errores importa más que la
  ergonomía; se reconsiderará para WAD/modelos.
- `unsafe` prohibido por defecto. Si aparece: bloque pequeño, invariantes
  documentados, prueba dedicada y revisión.

### C++ (runtime y código generado)

- C++20, `-Wall -Wextra -Wpedantic -Wconversion -Wshadow`,
  `-Werror` en CI, `clang-tidy` y `clang-format`.
- RAII, `std::unique_ptr`/`std::span`, tipos de tamaño fijo (`uint32_t`),
  nada de `malloc`/`free` en código nuevo.
- GoogleTest para pruebas (coherente con PS1Recomp).
- Sanitizers: ASan+UBSan en debug; TSan solo en módulos con hilos.
- `generated/` se compila como target separado; prohibido editar a mano.

### Plataforma

- **SDL3** para ventana, entrada, gamepad, audio y archivos.
- **SDL_GPU** para presentar el framebuffer (Vulkan/Metal/D3D12/OpenGL según
  plataforma). Se elige frente a wgpu porque el runtime es C++ y evita FFI
  Rust↔C++; se elige frente a bgfx porque la primera versión solo necesita
  presentar un framebuffer 2D y bgfx añade dependencia y shader pipeline.
- Interfaz `Renderer` propia: si en el futuro hacen falta efectos o
  depuración avanzada, se puede añadir un backend bgfx sin tocar el juego.
- **Rasterizador PS1 software** como referencia determinista. La GPU moderna
  solo presenta; no decide geometría, orden ni transparencia.
- CMake ≥ 3.24 con `CMakePresets.json` (`linux-debug`, `linux-release`,
  `windows-msvc`). Dependencias C++ por vcpkg manifest; se permite usar
  paquetes del sistema solo en desarrollo.
- Cargo workspace para las herramientas.

### Depuración y comparación

- PCSX-Redux como entorno principal de trazas (Lua/API, RAM, GPU, SPU).
- DuckStation como referencia visual y de compatibilidad.
- RenderDoc para el render moderno, Tracy para rendimiento.
- FFmpeg para comparación de vídeo/audio.
- `cargo-fuzz`/libFuzzer para parsers binarios.

## Consecuencias

- La primera fase solo requiere Rust; CMake/SDL3 se activan en la fase 3.
- El modo fiel no depende de la GPU moderna: el rasterizador software es la
  verdad y la presentación es reemplazable.
- Si SDL_GPU no cubre necesidades futuras, el cambio a bgfx queda localizado
  en `runtime/platform/renderer/`.
- Las dependencias C++ se fijan por manifiesto y hash; no se usan motores
  comerciales cerrados.

## Alternativas descartadas

- **wgpu:** excelente, pero obliga a FFI o a escribir el runtime en Rust; el
  código generado es C++.
- **Vulkan directo:** demasiado coste para presentar un framebuffer.
- **bgfx desde el día 1:** más superficie de integración de la necesaria.
- **Motor comercial (Unity/Unreal):** incompatible con la fidelidad y con la
  independencia del proyecto.
