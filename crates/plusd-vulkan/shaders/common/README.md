# common · contrato compartido

Todo lo que compilan **dos o más** categorías vive aquí. Esta carpeta no tiene
entry points: solo declaraciones, structs y funciones. Si un helper lo usa una
sola categoría, se queda en la carpeta de esa categoría (`scene/pbr.h`, por
ejemplo).

La recepción de sombras está aquí y no en `shadow/` porque la compilan `scene` y
`water`; `shadow/` solo produce el mapa. El layout de esta carpeta es el que
fijan los *pipeline layouts* de categorías que la incluyen.

## Sets compartidos

### Set 0 · datos de cuadro

| Binding | Recurso | Tipo Vulkan | Etapas | Tamaño |
| --- | --- | --- | --- | --- |
| 0 | `Camera` | `UNIFORM_BUFFER` | `VERTEX \| FRAGMENT` | 320 B |
| 1 | `LocalLighting` | `UNIFORM_BUFFER` | `FRAGMENT` | 2064 B |

Se actualiza una vez por cuadro. `Camera` es `std140`, todo `vec4`, sin relleno
oculto: 20 `vec4` (10 campos, `snow_trail[8]`, `atlas_origin`, `sun_direction`).
`LocalLighting` es `counts` (`vec4`) + `lights[8]` + `contacts[32]` + `blockers[24]`,
16 + 256 + 1024 + 768 B.

### Set 2 · sombras

| Binding | Recurso | Tipo Vulkan | Etapas |
| --- | --- | --- | --- |
| 0 | `ShadowMap` | `UNIFORM_BUFFER` (224 B) | `FRAGMENT` |
| 1 | `shadow_depth` | `COMBINED_IMAGE_SAMPLER` · `texture2DArray` · `D32_SFLOAT` · 3 capas | `FRAGMENT` |
| 2 | `shadow_sampler` | `SAMPLER` con comparación (`LESS_OR_EQUAL`) | `FRAGMENT` |

`ShadowMap` = `projections[3]` (192 B) + `params` + `splits` (32 B). El set 2 solo
existe en los pipelines que incluyen `sun.h`; no se declara en `shadow/`, que
solo escribe el mapa.

## Archivos

| Archivo | Contenido | Lo compilan |
| --- | --- | --- |
| `camera.h` | `Camera`, `world_to_clip`, `sky_color`, `with_fog` | `scene`, `water` |
| `local_light.h` | `LocalLighting`, `point_light`, `local_diffuse`, `contact_visibility` | `scene`, `water` |
| `sun.h` | `ShadowMap`, `sun_visibility`, selección de cascada | `scene`, `water` |
| `wind.h` | `wind_offset` (fase del sol) | `scene`, `shadow` |
| `math.h` | `linear_depth`, hash de campo, utilidades sin estado | varias |

## Reglas

- Un header de esta carpeta solo incluye otros headers de `common/`.
- Un binding nuevo compartido se añade aquí primero y después se refleja en el
  `pipeline layout` de cada consumidor; no se declara suelto en una categoría.
- `pbr.h` no está aquí: solo `scene` sombrea PBR. `water` tiene su propio
  sombreado y su contrato en `water/`.
