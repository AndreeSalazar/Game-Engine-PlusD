# Shaders WGSL del renderer WGPU

Cada categoría tiene fuentes compiladas por el pase que las usa.

| Carpeta | Fuentes y uso |
| --- | --- |
| [common/](common/) | Cámara, luz local, viento y lectura de sombras. |
| [scene/](scene/) | Terreno, modelos PBR y cielo. |
| [shadow/](shadow/) | Escritura de mapas de sombra. |
| [water/](water/) | Agua y reflejo planar. |
| [post/](post/) | Exposición, tone mapping y codificación de salida. |
| [ui/](ui/) | HUD y mira. |
| [Kernel-GPU](../../Kernel-GPU/shaders/compute/) | WGSL de visibilidad y selección LOD. El ejecutable entrega la fuente al renderer. |

Los módulos se incluyen en Rust y wgpu valida sus puntos de entrada al crear
pipelines. El [árbol Vulkan nativo](../../../VULKAN/plusd-vulkan/shaders/README.md) posee
sus propios GLSL y contratos de descriptores.
