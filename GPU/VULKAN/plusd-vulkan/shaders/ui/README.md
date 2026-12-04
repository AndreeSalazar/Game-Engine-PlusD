# ui · HUD y mira

Último pase de la cadena. Dibuja en píxeles de pantalla, después del tone mapping,
y no consulta la escena.

## Archivos

| Archivo | Etapas | Qué hace |
| --- | --- | --- |
| `hud.vert` / `hud.frag` | vertex + fragment | Quads de texto con atlas. |
| `reticle.vert` / `reticle.frag` | vertex + fragment | Mira procedural; no tiene descriptores. |

## Sets

### HUD

| Set | Binding | Recurso | Tipo Vulkan | Etapas |
| --- | --- | --- | --- | --- |
| 0 | 0 | `atlas` | `COMBINED_IMAGE_SAMPLER` · `R8_UNORM` | fragment |

### Mira

Sin sets. El resaltado entra por `instance_index`, no por un uniform.

## Entrada

| Location | Dato | Uso |
| --- | --- | --- |
| 0 | `bounds` vec4 (`xy` origen, `zw` tamaño) | HUD |
| 1 | `color` vec4 | HUD |
| 2 | `uv` vec4 (`xy` esquina 0, `zw` esquina 1) | HUD |

Seis vértices por quad, generados por índice; un quad por instancia.

## Estado

- Sin profundidad, sin cull.
- Mezcla `SRC_ALPHA` / `ONE_MINUS_SRC_ALPHA`. Si una fuente nueva entrega alfa
  premultiplicada, se declara aquí y se cambia el estado del pipeline, no el
  shader de cada elemento.
- Formato de salida: el mismo de la swapchain que usa `post/`, sin tone mapping
  adicional.
