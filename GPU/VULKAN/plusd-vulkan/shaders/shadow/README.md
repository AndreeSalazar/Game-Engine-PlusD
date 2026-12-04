# shadow · mapa de sombras en cascada

Esta categoría **solo escribe** el mapa. El muestreo de recepción vive en
`common/sun.h` (set 2) porque lo compilan `scene` y `water`; aquí no se declara
ese set.

## Archivos

| Archivo | Etapas | Qué hace |
| --- | --- | --- |
| `caster.vert` / `caster.frag` | vertex + fragment | Proyecta el caster con la matriz de una cascada y descarta por alfa. |

## Sets

| Set | Binding | Recurso | Tipo Vulkan | Etapas |
| --- | --- | --- | --- | --- |
| 0 | — | `Sun` | *push constant* (80 B) | `VERTEX \| FRAGMENT` |
| 1 | 0 | `albedo` | `COMBINED_IMAGE_SAMPLER` · `RGBA8_SRGB` | `FRAGMENT` |

`Sun` = `projection` (mat4, 64 B) + `params` (vec4, 16 B): fase del viento en `x`
y el resto de parámetros del sol. Cabe en el mínimo garantizado de 128 B de push
constants, así que no se necesita un uniform buffer por cascada ni por cuadro.
El pase se graba tres veces, una por capa, cambiando solo el push constant.

## Salida

- Attachment de profundidad `D32_SFLOAT` en `texture2DArray` de 3 capas.
- Sin color, sin cull (un caster de una cara debe proyectar igual), profundidad
  `LESS_OR_EQUAL`, escritura activa.
- El corte alfa usa el mismo `tint.a` que `scene/`; el umbral es un parámetro del
  pipeline, no un binding nuevo.

## Reglas

- Un caster nuevo usa este mismo pipeline: no se crea un `caster_*.frag` por
  modelo. Lo que cambia entre modelos es la textura y el umbral, no el shader.
- La cascada y el rango (`splits`) los decide el pase, no el shader.
- La transición del mapa de `DEPTH_ATTACHMENT` a `SHADER_READ_ONLY` pertenece a
  `command/`; aquí solo se documenta que ocurre antes del pase de escena.
