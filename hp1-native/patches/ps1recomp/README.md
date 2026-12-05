# Parche de PS1Recomp para HP1

El PoC no copia el árbol de PS1Recomp. En su lugar, este directorio guarda el
diff del runtime que hace posible el bring-up de HP1 sobre el recompilador.

- **Upstream:** <https://github.com/PS1Recomp/ps1-recomp>
- **Commit base:** `49c4a51` (`bios: route A0 firstfile and nextfile to the
  card search`)
- **Licencia:** GPL-3.0 (el parche deriva del proyecto original)
- **Alcance:** 29 archivos, ~2.550 líneas añadidas: HLE de `libcd`/`libpad`/
  `libgpu`, BIOS A0/B0/C0, eventos, CD-ROM, GPU, SPU, input, `main_host` y el
  detector de tablas de salto de overlays.

## Aplicar

```bash
cd hp1-native
git clone https://github.com/PS1Recomp/ps1-recomp local/vendor/ps1-recomp
cd local/vendor/ps1-recomp
git checkout 49c4a51
git submodule update --init --recursive
git apply --check ../../../patches/ps1recomp/hp1-runtime.patch
git apply ../../../patches/ps1recomp/hp1-runtime.patch
```

Después, sigue la receta de [`../../ps1recomp/README.md`](../../ps1recomp/README.md)
para generar el C++ recompilado, compilar `ps1Runtime` y ejecutar el juego.

## Qué no incluye

- **Código recompilado** (`recompiled*.cpp`): es un derivado del ejecutable
  del usuario y se mantiene en `local/ps1recomp/build/` (ignorado por Git).
- **Parches manuales sobre el C++ generado** documentados en el handoff
  (`docs/session-notes/2026-12-02-handoff.md`): reinyección de la tabla DIR
  tras `0x5C04C`, fallback del halt `0x10AF8`/`0x11094` y no-op de `0x5B714`.
  Son experimentos locales y se pierden al regenerar; no forman parte del
  runtime.
- **Datos del juego** (BIN/CUE, BIOS, `POTTER.DAT`, WADs): nunca se versionan.

## Verificar que el parche corresponde

```bash
cd local/vendor/ps1-recomp
git apply --check -R ../../../patches/ps1recomp/hp1-runtime.patch
```

Si el comando anterior pasa, el árbol local contiene exactamente el diff
publicado (más los cambios no versionados que se hayan hecho después).
