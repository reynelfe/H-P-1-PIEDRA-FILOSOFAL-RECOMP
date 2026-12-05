# Harness de pruebas diferenciales

Objetivo: demostrar que el port se comporta como el original, no que "compila
y se ve parecido". Cada comparación produce evidencia reproducible.

## Principios

- **Determinismo:** mismas entradas, mismo estado inicial, mismo resultado.
- **Aislamiento:** la traza del original y la del port se guardan por separado.
- **Comparación por capas:** función pura, subsistema, frame, visual y audio.
- **Tolerancia explícita:** una diferencia es un fallo salvo que esté
  documentada como intencional y aprobada.
- **Sin datos en el repo:** las trazas van a `traces-private/`.

## Niveles

### 1. Funciones puras / casi puras

Para una función `f(regs, mem_in) -> (regs_out, mem_out)`:

1. Capturar en PCSX-Redux: registros de entrada, memoria leída, punto de
   retorno y estado del coprocesador.
2. Ejecutar la función original en un arnés que detiene la CPU al volver.
3. Ejecutar la versión recompilada/reimplementada con el mismo estado.
4. Comparar registros, memoria escrita, flags y efectos (GTE, GPU, SPU).

Formato de caso:

```json
{
  "function": "0x00012345",
  "version": "slus-01415",
  "inputs": {"r4": 16, "r5": 0, "mem": "sha256:..."},
  "expected": {"r2": 42, "mem_writes": [{"addr": 134234112, "len": 16, "sha256": "..."}]}
}
```

### 2. Subsistemas

- GTE: vectores de prueba sintéticos + vectores capturados del juego.
- GPU: secuencia de primitivas, orden de OT, CLUT, transparencia, dithering.
- SPU: eventos de voz, duración, bucles, mezcla.
- CD-ROM: comandos, IRQ, sectores, XA.
- PSY-Q: contratos de VSync, DrawSync, Pad, heap.

### 3. Gameplay determinista

- Semilla y secuencia de entrada fijas (por frame).
- Registrar por frame: posición/rotación de actores, cámara, estado de
  scripts, escena, eventos, audio activo, hash del estado.
- Comparar frame a frame; el primer frame divergente se guarda con un dump
  de RAM y una captura.

### 4. Visual

- Resolución interna original, sin filtrado, misma región de pantalla.
- Capturas golden en PNG (no se publican si contienen arte del juego).
- Comparación por píxel con tolerancia configurable; se reportan píxeles
  distintos, geometría, orden de primitivas y UV.
- Modo mejorado: comparación estructural (geometría/orden) y tolerancia
  visual separada.

### 5. Audio

- Duración, sample rate, canales, eventos de inicio/stop, envolventes,
  bucles, sincronización con escenas.
- Comparación de forma de onda con tolerancia; no se publican samples.

## Bring-up del recompilador

Antes de comparar comportamiento hay que conseguir que el código recompilado
se ejecute sin calls sin emitir. PS1Recomp ofrece dos modos:

- por defecto, `recomp_dispatch` aborta con dirección, sitio de llamada y RA;
- `PS1_DISPATCH_PERMISSIVE=1` registra `Unknown target` y continúa, lo que
  permite inventariar funciones que el analizador no detectó.

Cada dirección ausente se añade con `ps1Analyzer --add-func`, se regenera el
C++, se recompila el runtime y se vuelve a ejecutar. El log de bring-up es
evidencia reproducible de qué funciones faltan y en qué orden se alcanzan.

Para una función pequeña, el caso mínimo es:

1. un PS-X EXE sintético con una función pura y entrada conocida;
2. `ps1Analyzer` + `ps1Recomp` sobre ese EXE;
3. un arnés C++ que inicialice `recomp_context` y RDRAM, llame a la función y
   compare registros/memoria con una referencia;
4. después, repetir con una función real de `EURO2.GAM` y una traza de
   PCSX-Redux.

## Herramientas

| Función | Herramienta |
|---|---|
| Trazas CPU/RAM/GPU | PCSX-Redux (Lua/API) |
| BIOS de referencia | `scph7502` PAL local en `bios/` (reconocido por DuckStation; ignorado, no se distribuye) |
| Referencia visual | DuckStation (copia PAL validada; no se versionan capturas) |
| Render moderno | RenderDoc |
| Perfil | Tracy |
| Vídeo/audio | FFmpeg |
| Memoria | ASan/UBSan/Valgrind |
| Parsers | cargo-fuzz/libFuzzer |

## Formato de resultados

```
tests/traces/<version>/<case>/
  case.json          entradas y expectativas
  original.json      registros/memoria/eventos del original
  port.json          registros/memoria/eventos del port
  diff.json          diferencias y tolerancias
  README.md          qué se comparó y qué no
```

## Criterio de aceptación

- Funciones puras: 100 % de igualdad en registros y memoria declarada.
- Subsistemas: 0 diferencias no documentadas.
- Gameplay: 0 divergencias en la secuencia de prueba acordada.
- Visual: diferencias dentro de la tolerancia aprobada.
- Audio: duración y eventos idénticos; forma de onda dentro de tolerancia.

## Limitaciones conocidas

- El original tiene temporización analógica (CD, SPU, VSync); las trazas
  deben capturarse con el mismo modelo de temporización.
- Los overlays se cargan desde CD; la traza debe registrar la versión del
  overlay y su hash.
- Un "frame perfect" no prueba todas las ramas; se necesitan casos dirigidos
  y cobertura de funciones.
