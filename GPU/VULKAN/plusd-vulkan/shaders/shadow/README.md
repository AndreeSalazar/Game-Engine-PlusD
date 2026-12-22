# shadow · plantilla de caster en cascada (CSM)

Esta categoría contiene los shaders de **caster de sombra** para el mapa de sombras en cascada. El muestreo de recepción vive en `cascades.glsl` (usado por `scene/` y `water/`).

## Archivos

| Archivo | Etapas | Qué hace |
|---|---|---|
| `caster.vert` | vertex | Proyecta el caster con la matriz luz-space de una cascada. Emite `vColor` para el fragment. |
| `caster.frag` | fragment | Profundidad-only con alpha test opcional (`vColor.a < 0.05` descarta). Umbral listo para conectar desde Rust. |
| `cascades.glsl` | fragment | Funciones de filtrado y muestreo de sombras (PCF, penumbra aproximada). Usado por escena/agua, no por el pase de caster. |
| `README.md` | — | Esta plantilla. |

## Push constants (contrato con Rust)

| Offset | Tamaño | Campo | Uso | Etapas |
|---|---|---|---|---|
| 0 | 64 B | `lightSpace` (mat4) | Vista×proyección de la luz para la cascada actual | VERTEX |
| 64 | 16 B | `params` (vec4) | x = alpha threshold, y = bias, z = depth span, w = padding | VERTEX + FRAGMENT |

## Cómo añadir un nuevo caster (sin crear shaders nuevos)

1. **No crees `caster_<modelo>.vert` ni `.frag`.** Usa el mismo pipeline de sombra (`caster.vert` + `caster.frag`).
2. Lo que cambia entre modelos es la malla, la textura (si hay alpha) y el umbral de alfa (`params.x`), no el shader.
3. El pase en Rust decide la cascada (matriz luz, splits, rango) y graba el mismo pipeline para cada capa, cambiando solo el push constant `lightSpace`.

## Integración en Rust

- `Pipeline::new_shadow()` (o flavor `Shadow`) crea el pipeline dedicado con `shaders/shadow/caster.vert` y `caster.frag`.
- El pase de sombra graba una vez por cascada, cambiando solo `lightSpace` en push constant.
- La transición del mapa de profundidad de `DEPTH_ATTACHMENT` a `SHADER_READ_ONLY` pertenece a `command/`; ocurre antes del pase de escena.

## Compilación

Los shaders se compilan con `glslc` y validan con `spirv-val` en `build.rs`. Añadir un archivo `.glsl` aquí requiere agregar su entrada a `build.rs` para que se recompile al cambiarlo.

## Salida esperada

- Attachment de profundidad `D32_SFLOAT` en `texture2DArray` de N capas (una por cascada).
- Sin color, sin cull, profundidad `LESS_OR_EQUAL`, escritura activa.
