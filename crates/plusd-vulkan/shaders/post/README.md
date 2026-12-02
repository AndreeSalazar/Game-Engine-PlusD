# post · exposición y tone mapping

Pase de pantalla completa que convierte el color HDR de escena al formato de la
swapchain. No conoce la geometría ni las luces.

## Archivos

| Archivo | Etapas | Qué hace |
| --- | --- | --- |
| `tone_map.vert` / `tone_map.frag` | vertex + fragment | Triángulo de pantalla completa, exposición, ACES y paso opcional a sRGB. |

## Sets

| Set | Binding | Recurso | Tipo Vulkan | Etapas |
| --- | --- | --- | --- | --- |
| 0 | 0 | `scene_color` | `SAMPLED_IMAGE` · HDR de escena | fragment |
| 0 | 1 | `PostParams` | `UNIFORM_BUFFER` (16 B) | fragment |

`PostParams` = `values` (`x` exposición, `y` = 1 si hay que codificar sRGB).
Se lee con `textureLoad` por coordenada de píxel, sin interpolación, así que no
se necesita sampler: el set usa `SAMPLED_IMAGE`, no `COMBINED_IMAGE_SAMPLER`.

## Estado

- Sin profundidad, sin cull, sin mezcla.
- Tres vértices generados por índice, sin buffer de vértices.
- El formato de salida es el color de la swapchain. Si la swapchain es
  `_SRGB`, `values.y` va a 0 y el hardware hace la codificación; si es `UNORM`,
  el shader la hace. La decisión se toma una vez en `frame/`, no por pase.

## Reglas

- Un efecto de post nuevo (bloom, viñeta, antialiasing) es un archivo más en esta
  carpeta y una entrada en la cadena de post, no un shader dentro de `scene/`.
- El HDR de entrada es el mismo que declara `frame/` (decisión 9 de
  `ARQUITECTURA.md`); este contrato cambia con esa decisión.
