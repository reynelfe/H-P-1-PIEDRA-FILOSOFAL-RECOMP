# Mapa de memoria

Estado: **parcial**. Solo se documenta lo verificado o lo que sirve de
hipótesis explícita.

## Cargas observadas

| Versión | Archivo | Entry | Text addr | Text size | Load | Fuente |
|---|---|---|---|---|---|---|
| SLES-03663 (PAL) | `SLES_036.63` | `0x103de8` | `0x100000` | `0xd800` | `0x80100000` | cabecera PS-X EXE |
| SLES-03663 (PAL) | `EURO2.GAM` | `0x5b274` | `0x10000` | `0x69000` | `0x80010000` | cabecera PS-X EXE |
| SLUS-01415 (NTSC-U) | `SLUS_014.15` | `0x103ddc` | `0x100000` | `0xd800` | `0x80100000` | cabecera PS-X EXE |
| SLUS-01415 (NTSC-U) | `US.GAM` | `0x5b2c8` | `0x10000` | `0x69000` | `0x80010000` | cabecera PS-X EXE |

`EURO1.GAM` (SLES-03662, notas PAL) no está en este equipo y no se incluye.

## Fórmula de offset

Para un PS-X EXE cargado en `text_addr`:

```
file_offset = 0x800 + (addr - text_addr)
```

Para `EURO2.GAM`: `0x800 + (addr - 0x10000)`.
Para `SLES_036.63`: `0x800 + (addr - 0x100000)`.

## Zonas conocidas (hipótesis PAL pendiente de verificar)

Las notas PAL citan:

- base de globales ASL `0x7C8C8`;
- tabla de lectura de campos `0x76750`;
- puntero raíz de actores `0x78A1C`;
- lista especial `0x78A3C`;
- salud como campo 111 / palabra `0x82980`.

Estas direcciones **no se usan** hasta verificarlas en `EURO2.GAM`. Se
registrarán aquí con el método de verificación y la versión exacta.

## Pendiente

- Mapa de overlays (si existen) con LBA, load address y hash.
- Regiones de heap y pila.
- VRAM (1 MiB) y buffers de GPU.
- Buffers de SPU y CD-ROM.
- Variables globales del motor y del juego.
