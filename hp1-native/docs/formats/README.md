# Documentación de formatos

Estado a 2026-11-15:

| Formato | Documento | Estado | Evidencia |
|---|---|---|---|
| PBP / PSISOIMG | [`pbp.md`](pbp.md) | documentado e implementado | PBP SLUS-01415 + tests sintéticos |
| ISO9660 / PS1 | [`iso9660-ps1.md`](iso9660-ps1.md) | documentado e implementado | SLES-03663 y SLUS-01415 |
| POTTER.DIR / POTTER.DAT | [`potter-dat-dir.md`](potter-dat-dir.md) | documentado e implementado | 202 entradas en ambas copias |
| WAD (secciones y DPSX/scripts) | [`wad.md`](wad.md) | parcial: extracción de scripts con puente MIT; parser Rust pendiente | `T1L1M000.WAD` |
| Scripts ASL | [`../asl/README.md`](../asl/README.md) | decodificador/desensamblador implementados; handlers pendientes | 2.139 instrucciones reales |
| Modelos / texturas / animaciones | pendiente | no iniciado | — |
| Audio (VAG/XA/CD-DA) | pendiente | no iniciado | — |
| FMV (`EA.STR`, `MOVIES`) | pendiente | no iniciado | — |

## Método

1. Describir el formato a partir de bytes observados, no de suposiciones.
2. Añadir un parser con límites y errores descriptivos.
3. Probar con datos sintéticos y con la copia real.
4. Registrar confianza y preguntas abiertas.
5. No copiar código de repositorios sin licencia.

## Datos

Los documentos no incluyen binarios ni volcados. Los ejemplos usan offsets y
tamaños, no contenido protegido.
