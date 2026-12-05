# Importación reproducible en Ghidra

> **Estado: ejecutado el 2026-11-15.** El procedimiento es reproducible y los
> resultados están en `generated/symbols/euro2-functions.csv`. Ver
> [`docs/functions/euro2-map.md`](../../docs/functions/euro2-map.md).

## Requisitos

- Ghidra (probado con la versión instalada en el sistema; registrar la versión
  exacta en el informe).
- `lab313ru/ghidra_psx_ldr` para importar PS-X EXE. **No tiene licencia
  explícita**: se instala y usa localmente, no se redistribuye ni se copia su
  código al repositorio.
- `lab313ru/psx_psyq_signatures` (opcional) para firmas PSY-Q.
- El ejecutable extraído por `hp1-disc` (no se versiona).

## Procedimiento

1. Extraer los archivos:

   ```bash
   cd tools/hp1-disc
   cargo run -- extract "../../../Harry Potter and the Philosopher's Stone (Europe) (Es,It,Pt).cue" \
     --out ../../local/extracted --what files
   ```

2. Verificar la identificación:

   ```bash
   cargo run -- identify "../../../Harry Potter and the Philosopher's Stone (Europe) (Es,It,Pt).cue"
   ```

   Esperado para SLES-03663: `EURO2.GAM`, entry `0x5b274`, load `0x80010000`,
   texto `0x10000..0x79000`.

3. Instalar el loader de PS-X EXE en Ghidra. En este equipo:

   ```bash
   # release 2026.11.08 para Ghidra 12.2
   unzip ghidra_12.2_PUBLIC_20261108_ghidra_psx_ldr.zip \
     -d ~/.config/ghidra/ghidra_12.2_DEV/Extensions/
   ```

   La ruta de usuario de Ghidra es `~/.config/ghidra/ghidra_<versión>_DEV`
   (no `~/.ghidra` en esta instalación).

4. Importar `local/extracted/EURO2.GAM`:
   - Formato: PS-X EXE (lo detecta el loader).
   - Lenguaje: MIPS little-endian 32 bits.
   - Base: `0x80010000` (la cabecera PS-X EXE la aporta; verificar).
   - Entry: `0x5b274`.

5. Aplicar firmas PSY-Q y comprobar la zona del SDK (las notas PAL citan
   `0x5b2b0`; en `EURO2.GAM` el entry es `0x5b274`, así que **no se asume** el
   mismo límite).

6. Exportar funciones y símbolos (script de la fase 1.3, pendiente) a
   `generated/symbols/` con formato estable.

7. Registrar en el informe:
   - versión de Ghidra;
   - commit del loader;
   - SHA-256 de `EURO2.GAM` (`90f67227…` para esta copia);
   - fecha y opciones de importación.

## Resultados (SLES-03663)

```bash
tools/ghidra/analyze.sh
```

- Ghidra 12.2, `ghidra_psx_ldr` 2026.11.08, loader PS-X EXE.
- `EURO2.GAM`: entry `0x5B274`, base `0x00010000`.
- **1.197 funciones** exportadas: 556 de juego, 640 SDK/PSY-Q.
- Nombres PSY-Q: `PadEnableCom`, `VSync`, `printf`, `SetDefDrawEnv`, etc.
- CSV: `generated/symbols/euro2-functions.csv`.
- Proyecto y log: `local/ghidra-project/`, `local/ghidra-analysis.log`
  (ignorados).

Ghidra y el analizador de PS1Recomp no coinciden en el número de funciones
(1.197 frente a 1.556); ver la comparación en el mapa.

## Reglas

- No se importa el ISO completo: solo el ejecutable extraído.
- No se suben a Git ni el ejecutable ni el proyecto `.gpr`/`.rep` si contiene
  bytes del juego.
- Las direcciones de las notas PAL se verifican contra `EURO2.GAM` antes de
  usarlas.
- Un símbolo con nombre provisional se marca como tal en
  `docs/functions/`.
