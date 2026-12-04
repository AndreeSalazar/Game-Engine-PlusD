# scene · terreno, modelos y cielo

Pipelines que dibujan la escena opaca antes del post. Comparten el set 0 y el
set 2 de `common/`; el set 1 es el material.

B03a ya compila `preview.vert` y `preview.frag`. El vertex shader genera tres
posiciones por índice, el fragment shader interpola color y el pipeline usa un
layout vacío y el formato de la swapchain. B03b usa `terrain.vert` y
`terrain.frag` con posiciones y normales intercaladas (24 B), índices u32,
D32 y una cámara de 64 B por push constants. Los sets de la tabla describen
la futura escena con materiales, sombras y luces.

## Archivos

| Archivo | Etapas | Qué dibuja |
| --- | --- | --- |
| `terrain.vert` / `terrain.frag` | vertex + fragment | Valle indexado con iluminación direccional y color por pendiente. Implementado. |
| `model.vert` / `model.frag` | vertex + fragment | Malla instanciada con albedo, normales y corte alfa. |
| `sky.vert` / `sky.frag` | vertex + fragment | Triángulo de pantalla completa con el color del cielo. |
| `pbr.h` | incluye | `shade_pbr`, `pbr_direct`, `pbr_environment`. |

## Sets

| Set | Origen | Contenido |
| --- | --- | --- |
| 0 | `common/camera.h`, `common/local_light.h` | Cámara y luces locales. |
| 1 | este directorio | Material (tabla siguiente). |
| 2 | `common/sun.h` | Mapa de sombras en cascada. |

### Set 1 · material

| Binding | Recurso | Tipo Vulkan | Etapas |
| --- | --- | --- | --- |
| 0 | `base_color` | `COMBINED_IMAGE_SAMPLER` · `RGBA8_SRGB` | fragment |
| 1 | `normal_map` | `COMBINED_IMAGE_SAMPLER` · `RGBA8_UNORM` | fragment |
| 2 | `metallic_roughness` | `COMBINED_IMAGE_SAMPLER` · `RGBA8_UNORM` | fragment |
| 3 | `occlusion` | `COMBINED_IMAGE_SAMPLER` · `R8_UNORM` | fragment |
| 4 | `emission` | `COMBINED_IMAGE_SAMPLER` · `RGBA8_SRGB` | fragment |
| 5 | `Material` | `UNIFORM_BUFFER` (32 B) | fragment |

`Material` = `surface` (`metallic`, `roughness`, relieve, AO) + `emissive_and_pbr`
(`rgb` emisivo, `w` = 1 si el material usa PBR). Los cinco pares
textura/sampler de WGPU se combinan en un binding cada uno: Vulkan tiene
*combined image samplers* y así el set ocupa seis descriptores en vez de diez.
La comparación con WGPU se hace por contenido, no por número de binding.

## Entrada de vértices

| Location | Dato | Uso |
| --- | --- | --- |
| 0 | `position` vec3 | todos |
| 1 | `normal` vec3 | terreno y modelos |
| 2–4 | base del modelo (`x`, `y`, `z` como vec4) | instancias |
| 5 | `translation` vec4 | instancias |
| 6 | `tint` vec4 | instancias; `a` = corte alfa |
| 7 | `uv` vec2 | solo modelos |

## Estado fijo

- Profundidad `D32_SFLOAT`, prueba y escritura activas, `LESS_OR_EQUAL`.
- Cull trasero; el cielo se dibuja con la prueba de profundidad desactivada.
- Push constants: ninguno. La cámara ya viaja en el set 0 y el material en el
  set 1, así que un pipeline nuevo no gana uniformes sueltos.
