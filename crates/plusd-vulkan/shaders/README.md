# Shaders de la pista Vulkan

Un shader pertenece a la categoría que lo compila. Lo que compilan dos o más
categorías vive en `common/`; ninguna carpeta incluye a otra.

| Carpeta | Contenido | Etapas |
| --- | --- | --- |
| `common/` | Cámara, luces locales, recepción de sombras, viento y matemáticas compartidas. | — |
| `scene/` | Terreno, modelos con material PBR y cielo. | vertex + fragment |
| `shadow/` | Proyección de proyectores; escribe el mapa, no lo lee. | vertex + fragment |
| `water/` | Superficie de agua y reflejo planar. | vertex + fragment |
| `post/` | Exposición y tone mapping. | fullscreen |
| `ui/` | HUD y mira. | vertex + fragment |
| `compute/` | Visibilidad de terreno y argumentos indirectos. | compute |

## Convención de sets

| Set | Uso | Dueño del contrato |
| --- | --- | --- |
| 0 | Datos por cuadro del pase (cámara, luces; en `shadow/`, el sol por push constant) | `common/` |
| 1 | Superficie: material, agua o atlas, según el pase | la categoría del pase |
| 2 | Mapa de sombras en cascada | `common/sun.h` |

El set 2 no se declara en `shadow/` porque allí solo se escribe el mapa; la
recepción la compilan `scene/` y `water/`.

## Reglas

- Cada carpeta documenta su contrato de descriptores en su propio `README.md`.
- Un binding nuevo se añade al contrato y al `pipeline layout` a la vez. No se
  inventan bindings sobre la marcha.
- El lenguaje fuente está abierto (decisión 7 de `GPU/VULKAN/ARQUITECTURA.md`):
  GLSL con `shaderc`, WGSL con `naga` o HLSL con `dxc`. El contrato de descriptores
  no cambia con esa decisión.
- El crate compila con `include_str!` desde su propia carpeta; no hay rutas
  mágicas.
- El SPIR-V generado no se versiona: se produce en el build.
