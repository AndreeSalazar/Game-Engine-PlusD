# water · superficie y reflejo planar

Pase transparente después de la escena opaca: lee la profundidad ya resuelta para
el color del fondo y la escena reflejada para el reflejo.

## Archivos

| Archivo | Etapas | Qué hace |
| --- | --- | --- |
| `water.vert` / `water.frag` | vertex + fragment | Reconstruye el plano desde `bounds` y sombrea con Fresnel, profundidad de orilla y espuma. |

## Sets

| Set | Origen | Contenido |
| --- | --- | --- |
| 0 | `common/camera.h`, `common/local_light.h` | Cámara, sol, niebla y luces locales (destellos). |

Hoy el agua no muestrea el mapa de sombras: su contrato no declara el set 2. Si
un día lo necesita, se añade aquí y en el `pipeline layout` de este pase; no se
hereda por copiar el de `scene/`.

### Set 1 · agua

| Binding | Recurso | Tipo Vulkan | Etapas |
| --- | --- | --- | --- |
| 0 | `WaterUniform` | `UNIFORM_BUFFER` (32 B) | vertex + fragment |
| 1 | `scene_depth` | `COMBINED_IMAGE_SAMPLER` · `texture2D` · `D32_SFLOAT` | fragment |
| 2 | `reflected_scene` | `COMBINED_IMAGE_SAMPLER` · `texture2D` · formato HDR de escena | fragment |

`WaterUniform` = `bounds` (`min.xy`, `max.xy` del plano) + `level_and_phase`
(nivel del agua, fase de ola, `z` = 1 si hay reflejo planar).

## Estado

- Seis vértices, sin buffer de vértices ni de índices.
- Mezcla alfa con `SRC_ALPHA` / `ONE_MINUS_SRC_ALPHA`; el shader devuelve opacidad
  calculada, no `1.0`.
- Sin escritura de profundidad, con prueba `LESS_OR_EQUAL` contra la escena opaca.
- Cull desactivado: el plano se ve desde ambos lados.
- El reflejo se produce en un pase aparte con la cámara espejada; este shader solo
  consume el resultado. No crea el target.

## Reglas

- El formato de `reflected_scene` debe coincidir con el color de escena que
  elige `frame/`; si cambia la decisión 9 de `ARQUITECTURA.md`, se cambia aquí y
  en `post/`.
- `scene_depth` no se copia: se muestrea el attachment ya resuelto.
