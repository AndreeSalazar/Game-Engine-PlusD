# Validación de PlusD

Lanzar las pruebas desde la raíz del repositorio con PowerShell 7.
El lanzador principal `tools/plusd.ps1 -Offline -Backend ash` aplica la
puerta estructural, formato, Clippy y tests; los siguientes son ensayos
adicionales con alcance explícito.

| Área | Pruebas |
| --- | --- |
| `structure/` | Fronteras de crates y rutas/sintaxis de tools. |
| `window/` | Resize, minimizar/restaurar, reconstrucción, WGPU/ash, evidencia Nieves. |
| `assets/` | GLB, rig, pesos, clips, MASK, SSR, sombra animada. |
| `render/` | SPIR-V y referencia de render. |
| `nieves-physics/` | Fractura, FEM, colisiones, ruinas, persistencia, impactos. |
| `nieves-snow/` | Clima, nieve, huellas, acumulación y LOD. |
| `nieves-lighting/` | Faroles, cascadas, sombras, color y perfil visual. |
| `nieves-world/` | Refugio, arte, ojos, puertas, interior, servicio. |

Los GLB sintéticos se generan en `tools/fixtures/`; las pruebas de GPU
son separadas de la puerta CPU. No lanzar una prueba de ventana larga
mientras el usuario está usando Blender. La compatibilidad del comando
`vulkan_glb_window_cycle.ps1` se mantiene en esta carpeta.
