# Render de PlusD

| Carpeta | Responsabilidad | Selector |
| --- | --- | --- |
| [WGPU](WGPU/README.md) | Renderizador raster compartido, shaders WGSL, material, sombra, agua, post y kernel de visibilidad. | `-Backend wgpu` ejecuta WGPU sobre Vulkan. |
| [Vulkan con ash](VULKAN/README.md) | Dispositivo, memoria, sincronización, swapchain y shaders GLSL/SPIR-V del renderer nativo. | `-Backend ash` abre el valle o una costa. |
| [Direct3D 12](D3D12/README.md) | Ruta Windows y receptor D3D12 de HOST PORT como ejemplo independiente. | `-Backend d3d12` ejecuta el juego con el backend DX12 de WGPU. |

La ruta D3D12 reutiliza `plusd-render`. La implementación nativa en esta
estructura es Vulkan con `ash`. El ejecutable raíz conecta los paquetes y
mantiene el contenido de las escenas independiente de los renderizadores.

Dentro de cada renderer, los shaders se agrupan por función. Empieza por
`common`, `scene`, `shadow`, `water`, `post` o `ui`. El kernel WGSL vive
junto a WGPU. `compute` pertenece al árbol de shaders Vulkan. Las reglas
de verificación del workspace están en [AGENTS.md](../AGENTS.md).
