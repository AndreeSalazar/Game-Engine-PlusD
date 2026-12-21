# Herramientas de PlusD

| Categoría | Entrada |
| --- | --- |
| Arranque | `plusd.ps1` verifica y ejecuta; los lanzadores `.cmd` conocidos se mantienen aquí. |
| Rendimiento | `plusd-profile.ps1` y `plusd-nieves-bench.ps1`; no son parte del juego. |
| Validación | `validation/`: ciclo de ventana ash y WGPU, SPIR-V, referencias de render y `nieves-look.ps1` (captura y paseo A/B), y `nieves-weather.ps1` (clima y superficie), y `nieves-snow.ps1` (proyección 3D de copos). `nieves-eyes.ps1` compara descarte, linterna y colisiones; `nieves-materials.ps1` verifica empuje y polvo de fractura. |
| Python | [Construcción para blender](../Construcción%20para%20blender/README.md) reúne los scripts de personajes, entornos, inventario, conversión y Houdini. |
| Generación de contenido | `make-*`, `write-*` y auxiliares compartidos. Varios consumen rutas relativas a `tools/`: no moverlos sin actualizar y probar al consumidor. |

Los binarios, cachés y registros recién generados se quedan en `target/`.
La evidencia que se quiera conservar va a `No incluye/Evidencia/`, fuera de Git.
