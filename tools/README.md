# Herramientas de PlusD

La entrada principal permanece en la raíz de tools: `plusd.ps1`. Para Windows
con una política que no permite scripts sin firma, usa `plusd.cmd`, que
invoca PowerShell 7 con autorización solo para ese proceso, sin cambiar
la configuración del sistema. Ejecuta solo código de confianza.

    .\tools\plusd.cmd -Offline -Backend ash
    .\tools\plusd.cmd -Offline -Run -Backend ash

| Carpeta | Responsabilidad |
| --- | --- |
| [launchers/costa](launchers/costa/) | Lanzadores de Costa, Leonida y Mandy. |
| [launchers/nieves](launchers/nieves/) | Lanzadores de Nieves, clima, refugio y destrucción. |
| [launchers/diagnostics](launchers/diagnostics/) | Laboratorios gráficos, Software RT. |
| [profiling](profiling/) | Perfiles de rendimiento de Costa, Nieves y visor GLB. |
| [capture](capture/) | Exportación de impacto y capturas por cuadro. |
| [content](content/) | Generadores y conversores JS de contenido, incluyendo sus auxiliares. |
| [fixtures](fixtures/) | Generadores Python de GLB originales para pruebas. |
| [validation](validation/README.md) | Pruebas por subsistema y verificación del motor. |

`Costa.cmd` y `NievesVulkan.cmd` de esta raíz son accesos compatibles a los
lanzadores principales. Los demás lanzadores se encuentran en su familia.
`validation/vulkan_glb_window_cycle.ps1` mantiene compatibilidad con el
comando anteriormente documentado.

Ejemplos:

    .\tools\launchers\nieves\NievesVulkan.cmd
    .\tools\launchers\diagnostics\SoftwareRT.cmd
    pwsh -NoProfile -ExecutionPolicy Bypass -File tools/validation/assets/glb_mixed_rig_test.ps1
    pwsh -NoProfile -ExecutionPolicy Bypass -File tools/validation/window/vulkan_glb_window_cycle.ps1 -Nieves

Los scripts de arte de Blender/Houdini permanecen en
[Construcción para blender](../Construcción%20para%20blender/README.md).
No depositar binarios, registros ni caché en tools: resultados temporales
en target y evidencia/local privada en No incluye.

Para comprobar la organización sin abrir ventanas:

    pwsh -NoProfile -ExecutionPolicy Bypass -File tools/validation/structure/tools-layout.ps1

Verifica rutas concretas del repositorio, raíces de scripts, sintaxis e
imports. Requiere Node.js y Python para revisar sus lenguajes; no añade
esas dependencias a la compilación Rust.
