# HP1 Recomp — proyecto Godot

Proyecto Godot creado para trabajar la **capa de inspección y prototipado
visual** del recomp de HP1 con ayuda de IA. El runtime nativo
([`../hp1-native`](../hp1-native)) es C++/CMake, las herramientas de disco son
Rust y las fuentes de verdad del port siguen siendo sus trazas (`PS1_METRICS`,
`PS1_VRAM_DUMP_PATH`, `PS1_RAM_DUMP_FRAME`, `HP1_TRACE_*`).

## Godot AI (MCP)

- Addon: `addons/godot_ai` v4.4.2 (release oficial, SHA-256 verificado).
- Plugin habilitado en `project.godot`.
- Cliente: OpenCode, servidor MCP global `godot-ai` (47 herramientas).
- Telemetría: desactivada (`godot_ai/telemetry_enabled = false`).

### Abrir el proyecto

```sh
# Desde la raíz del repositorio
godot --editor --path hp1-godot
```

El servidor MCP solo existe mientras este editor está abierto. El dock
**Godot AI** muestra el estado del servidor y el botón **Configure** para otros
clientes. Si el editor no está abierto, las herramientas responden
`PLUGIN_DISCONNECTED`.

### Comprobar la conexión

```sh
opencode mcp list        # godot-ai debe salir "connected"
```

En OpenCode las herramientas quedan en el namespace `godot-ai`
(`editor_state`, `scene_get_hierarchy`, `node_create`, `script_patch`, …).

## Herramientas del proyecto

### `tools/vram_report.gd` — informe de volcados VRAM

Lee los PPM de 1024×512 que escribe el runtime y, para cada una de las dos
páginas de display (`0,0` y `0,256`), imprime:

- `nonblack`: porcentaje de píxeles con luz (detecta frames negros),
- `luma`: luminancia media,
- `diff`: diferencia con el volcado anterior (detecta congelados y animación).

```sh
# Desde la raíz del repositorio
godot --headless --path hp1-godot \
  -s tools/vram_report.gd -- <directorio-o-ppm-absoluto>...
```

Salida real sobre los dumps del bloqueo del prólogo:

```
shot_09000.ppm  page0  nonblack= 99.9%  luma= 23.7  diff=n/a
shot_10000.ppm  page0  nonblack= 99.9%  luma= 22.8  diff=96.4%
shot_12000.ppm  page0  nonblack=  0.0%  luma=  0.0  diff=100.0%
shot_14000.ppm  page0  nonblack=  0.0%  luma=  0.0  diff=  0.0%
```

Ventaja frente a los scripts ad-hoc: una sola implementación, ejecutable en
CI o desde el agente, sin depender de ImageMagick ni de Python.

### Siguiente herramienta prevista: `frame inspector`

Escena que carga un directorio de volcados y muestra:

1. las dos páginas de display lado a lado, recortadas al área visible,
2. el `diff` entre frames consecutivos,
3. (cuando exista) el volcado de RAM asociado al frame para correlacionar
   `[0x7759C]` (estado), `[0x78984]` (callback del efecto) y el retorno del
   paso `0x2441C` con lo que se ve en pantalla.

Se construirá con `godot-ai` (`scene_manage`, `node_create`, `script_attach`).

## Flujo con el runtime nativo

```sh
# 1. El runtime produce evidencia (desde hp1-native)
cd hp1-native
PS1_VRAM_DUMP_PATH=local/ps1recomp/build/vram.ppm \
PS1_SHOT_EVERY=2000 PS1_SHOT_DIR=local/ps1recomp/build/shots \
  local/vendor/ps1-recomp/build/ps1Runtime/ps1Runtime \
  --config ps1recomp/hp1_runtime_loader.toml

# 2. Godot la analiza o la muestra (desde la raíz del repositorio)
cd ..
godot --headless --path hp1-godot -s tools/vram_report.gd -- \
  hp1-native/local/ps1recomp/build/shots
```

## Uso del addon en otro proyecto Godot

Copia `addons/godot_ai` a `<otro-proyecto>/addons/` y actívalo en
**Project → Project Settings → Plugins**. No extraigas una versión nueva
encima de una existente: usa **Update** en el dock.

## Notas

- Un solo editor con el servidor a la vez (puertos 8000/9500).
- Para actualizar: dock → **Update** (verifica firma y ficheros).
- El recomp nativo no se edita con Godot AI; este proyecto es la capa Godot.
- Godot no sustituye la evidencia del runtime: solo la presenta.
