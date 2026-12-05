# common · contrato compartido

`common/` se reserva para código GLSL consumido por más de una categoría y con
un contrato de pipeline compatible. Todavía no contiene headers ejecutables;
este README describe el criterio, no layouts futuros como si ya estuvieran
implementados.

La iluminación de escena actual pertenece a `scene/sondas.glsl` y se compila en
`scene/terrain.frag`. Su bloque `SceneProbeData` usa el set 0, binding 5:

| Campo | Tamaño | Uso |
| --- | ---: | --- |
| `previousPose[3]` | 48 B | pose anterior del actor |
| `header` | 16 B | cantidad de sondas, bloqueadores y luces locales |
| `probes[16]` | 768 B | posición/radio, dirección/fuerza y color lineal |
| `blockers[16]` | 512 B | cajas AABB de visibilidad de sondas |
| `pointLights[8]` | 256 B | posición/radio y RGB lineal/lúmenes |
| **Total** | **1600 B** | bloque `std140`, todo en `vec4` |

La cámara y el ciclo de luz viajan en push constants del shader de escena. El
binding 0 conserva la paleta de vértices; los bindings 1–4 son mapas de suelo y
muelle. Las luces puntuales aún son específicas de Costa y no forman un set de
iluminación reutilizable por todos los pipelines.

Al promover código aquí, registra quién lo consume, su layout Vulkan, tamaño,
etapas y alineación. No declares descriptores de `scene`, `water` o `shadow`
como disponibles hasta que cada pipeline los cree y actualice.
