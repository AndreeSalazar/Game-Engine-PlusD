# Organización de src

## Ejecutables del paquete

| Archivo | Responsabilidad | Backend |
| --- | --- | --- |
| src/main.rs | Sandbox de juego existente y composición de crates. | WGPU por defecto (feature wgpu-game). |
| src/bin/plusd-vulkan.rs | Aplicación nativa de la escena Costa y la ruta HOST PORT de cuadros. | Vulkan con ash (feature vulkan-preview). |

El lanzador tools/plusd.ps1 inicia ash por defecto. La aplicación Vulkan de Costa se ejecuta con tools/plusd.ps1 -Offline -Run -Backend ash -Sector 'projects/Costa PlusD/Assets/Paseo.scene.json'. Es un proceso independiente del sandbox WGPU; este cambio organiza y nombra claramente la vertical slice nativa, no afirma que el sandbox completo ya use ash.

## Módulos de la app Vulkan

- [project.rs](vulkan/project.rs) valida el manifiesto del proyecto ash. Comparte la lectura acotada y la resolución de recursos con el sandbox mediante [project/paths.rs](project/paths.rs).
- [session.rs](vulkan/session.rs) conecta entrada, cámara y locomoción con la escena. [Proyectos ash](../docs/PROYECTOS-ASH.md) describe el contrato de datos.
- src/vulkan/coast/ carga la escena Costa, coloca actores y props, prepara materiales y conecta el recorrido con el renderer.
- src/vulkan/gpu_batch/ valida y convierte los cuadros de entrada de HOST PORT antes de presentarlos.
- GPU/VULKAN/plusd-vulkan/ posee la API Vulkan: contexto, dispositivo, memoria, comandos, swapchain, pipelines, pases y shaders.

La app entrega datos a la API segura del renderer. Los módulos de escena no deben crear otra instancia/dispositivo, duplicar sincronización Vulkan ni llamar directamente a ash. Las reglas de carpetas y shaders están en GPU/VULKAN/ARQUITECTURA.md.

## Regla para ampliar

Un sistema solo se extrae a un crate cuando tiene un consumidor real fuera de esta app. La lógica general de juego que deba servir también a WGPU debe vivir en crates comunes; los adaptadores de backend y la escena de referencia permanecen en sus carpetas propias.
