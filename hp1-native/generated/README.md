# Código generado

| Directorio | Contenido | ¿Se publica? |
|---|---|---|
| `recomp/` | MIPS → C++ generado desde el ejecutable del usuario | **no por defecto** (derivado del juego; revisar antes) |
| `symbols/` | Tablas de funciones, direcciones y nombres | sí, si no contiene bytes del juego |

Reglas:

- Se regenera desde la copia del usuario y la configuración versionada.
- Nunca se edita a mano.
- `recomp/` está ignorado por Git; el CI no lo necesita.
- Un símbolo con nombre provisional se marca como tal.
- No se incluyen rutas absolutas ni datos de la copia.
