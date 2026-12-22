# post · SSR (reflejos en pantalla para superficies opacas)

## Archivo

| Archivo | Etapas | Qué hace |
|---|---|---|
| `ssr.frag` | fragment (módulo de inclusión) | Raymarching de reflejo en pantalla contra profundidad y normales. Para metal, vidrio y suelo mojado. Se incluye desde `scene/compose.frag`, no se compila por separado. |

## Contrato de entrada

| Parámetro | Tipo | Uso |
|---|---|---|
| `origin` | vec3 | Posición del píxel en espacio de cámara |
| `viewDir` | vec3 | Dirección hacia la cámara (normalizada) |
| `normal` | vec3 | Normal de superficie en espacio de cámara |
| `roughness` | float | 0.0 espejo, 1.0 difuso |
| `metalness` | float | 0.0 dieléctrico, 1.0 metálico |
| `size` | ivec2 | Tamaño de pantalla en píxeles |
| `scale` | float | Escala de proyección (misma que `reflejo-pantalla.glsl`) |
| `maxDistance` | float | Distancia máxima de raymarch (metros) |

## Salida

`vec3` — color reflectido. Devuelve negro si no hay acierto o el material no es reflectivo (metalness < 0.15 y roughness > 0.6).

## Reglas de integración

1. Incluir desde `scene/compose.frag`: `#include "../post/ssr.glsl"`.
2. Llamar solo para píxeles opacos estáticos (`staticSurface(scene.a)` true), excluyendo agua y cabelllo.
3. No requiere nuevos bindings Vulkan: reusa `sceneHDR` (binding 0), `geometry` (binding 1) y `sceneLight` (binding 8).
4. La atenuación por roughness y metalness la controla el llamador; el shader no asume valores de material.

## Límites actuales

- Solo refleja lo visible en pantalla (no refleja objetos fuera de cámara ni detrás del espectador).
- Un rayo por píxel, 48 pasos máximos; coste proporcional a la extensión de proyección.
- No hay reproyección temporal ni difmisión por mipmap; para roughness alta el reflejo se atenúa en lugar de difuminar.

## Compilación

Agregado a `build.rs`: se compila con `glslc` y valida con `spirv-val` al cambiar el archivo (`shaders/post/ssr.frag`).
