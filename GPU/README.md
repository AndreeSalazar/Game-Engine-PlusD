# Renderizadores y backends

PlusD mantiene contratos de escena y contenido separados de cada implementación de GPU. Cada backend posee sus shaders, recursos, sincronización y presentación; no se deben filtrar tipos de ash, wgpu o Direct3D a la lógica del juego.

## Prioridad y estado

| Backend | Papel en el proyecto | Estado actual |
| --- | --- | --- |
| Vulkan nativo con ash | Ruta gráfica prioritaria de PlusD. Control de dispositivo, memoria, comandos, sincronización, swapchain y shaders GLSL/SPIR-V. | Prototipo funcional para visores y escenas Costa. La configuración del workspace aún lo llama vulkan-preview; consultar [ESTADO_COSTA.md](../projects/Costa%20PlusD/ESTADO_COSTA.md). |
| WGPU | Backend alternativo y actual base del ejecutable sandbox. Mantiene shaders WGSL y permite compartir la API de alto nivel. | Es la ruta predeterminada de Cargo para sandbox. No es la misma implementación que ash; tools/plusd.ps1 inicia ash por defecto. |
| Direct3D 12 | Carril aislado para investigación del HOST PORT y ejemplo de interoperabilidad. | El ejemplo actual usa el backend DX12 de WGPU; no es un renderer nativo D3D12 completo equivalente al de ash. |

La prioridad futura es consolidar Vulkan y promoverlo a backend soportado al completar P1 del [roadmap](../docs/ROADMAP.md). Ese cambio debe ser explícito y medido; los documentos no deben llamar “predeterminado” a un backend hasta que Cargo y el lanzador realmente lo hagan.

## Organización

- VULKAN/plusd-vulkan/: módulos Rust, creación de recursos y presentación Vulkan con ash.
- VULKAN/plusd-vulkan/shaders/: shaders GLSL y artefactos SPIR-V de Vulkan.
- WGPU/plusd-render/: renderer WGSL y superficie wgpu.
- WGPU/Kernel-GPU/: kernel de visibilidad y utilidades WGSL.
- D3D12/: ejemplos y adaptadores experimentales D3D12.

Dentro de cada renderer, agrupar shaders por función: common, scene, shadow, water, post y ui. Mantener compartidas solo las estructuras de escena y contratos de material que tengan más de un consumidor real.

## Reglas de integración

1. La aplicación entrega una escena y configuración del cuadro; el backend elige cómo prepararla y dibujarla.
2. Cada backend declara capacidades y límites al iniciar. No asumir formatos, extensiones o colas disponibles.
3. Vulkan define explícitamente dependencias y accesos de memoria. Registrar transiciones de layout y barreras junto al pase que las requiere.
4. Una función gráfica nueva incluye perfil bajo/alto si cambia mucho el coste, y añade métricas antes de ampliarse al mundo.
5. Comparar backends con la misma escena, cámara, resolución, assets y materiales; presentar diferencias de soporte en vez de afirmar equivalencia visual.
