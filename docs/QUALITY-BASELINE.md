# Perfil reproducible de la escena Costa

## Carril P0

| Campo | Definición |
| --- | --- |
| Qué hace | Compila la app Vulkan ash y recorre la escena Costa con entrada determinista, validación y temporizadores Vulkan. |
| Qué consume | `projects/Costa PlusD/Assets/Paseo.scene.json`, ciclo de luz de Costa, binario `plusd-vulkan`, cargador/driver Vulkan y equipo local. |
| Qué entrega | Logs y JSON por perfil con commit, OS, adaptador, driver, resolución, CPU de proceso, pico de memoria, tiempos GPU por pase y mensajes de validación. |
| Por qué existe | Fija una comparación verificable antes de aumentar el coste visual y evita confundir compilación, CPU, GPU y espera de presentación. |
| Archivos dueños | `tools/plusd-profile.ps1`, `src/bin/plusd-vulkan.rs`, esta guía, `docs/ROADMAP.md` y `projects/Costa PlusD/ESTADO_COSTA.md`. |
| Prueba de salida | Ejecutar el perfil y revisar los logs JSON; verificar 0 mensajes de validación, cuadros completos, tiempos GPU disponibles y capturas visuales manuales comparables. |

## Ejecución

Desde la raíz del repositorio, en PowerShell:

```powershell
.\tools\plusd-profile.ps1
```

El valor predeterminado compila con Cargo offline y ejecuta dos perfiles Vulkan: día soleado a las 16:00 e iluminación nocturna soleada a las 21:00. Cada perfil mide 600 cuadros útiles a 1280 × 720 y presenta 60 cuadros extra para drenar consultas GPU pendientes (660 presentados). El replay del Paseo avanza la cámara/personaje de forma fija al inicio y deja la mayor parte de la captura quieta para que haya ventanas comparables. La ventana del motor se muestra durante la captura.

Opciones:

```powershell
.\tools\plusd-profile.ps1 -Lighting day
.\tools\plusd-profile.ps1 -Lighting night -Frames 1200
.\tools\plusd-profile.ps1 -Reference2x
.\tools\plusd-profile.ps1 -StaticHistory
```

`-Frames` debe ser múltiplo de 60. `-Reference2x` mide la ruta a 2560 × 1440. `-StaticHistory` activa la reproyección experimental existente. La validación Vulkan se activa por defecto; `-WithoutValidation` la omite y deja anotado ese hecho.

## Artefactos y lectura

Cada ejecución escribe bajo `No incluye/Perfiles Vulkan/<UTC>/`. `build.log` conserva la compilación; cada condición tiene `stdout.log`, `stderr.log` y `summary.json`; `index.json` enumera perfiles y estados. Esa carpeta está excluida de Git porque los resultados dependen del equipo.

- `build.elapsedSeconds` separa el coste de compilar de la ejecución.
- `run.processCpuMilliseconds` suma el tiempo de CPU del proceso, no es tiempo CPU por cuadro. `replay.measuredFrames` son los cuadros de análisis y `replay.timingDrainFrames` los adicionales para que la última ventana de timestamps llegue a la bitácora.
- `run.peakWorkingSetMiB` es el máximo working set observado mientras se ejecuta.
- `gpuTimingWindows` contiene medias GPU de sombras, escena y composición/historial por ventanas de 60 cuadros. Si el dispositivo no expone timestamps, no habrá muestras y el perfil aparecerá incompleto.
- `vulkanValidationMessageCount` cuenta errores y avisos que emite la capa. Un conteo cero sólo describe esa ejecución y sus rutas recorridas.

La línea temporal del perfil y las medias de pases no sustituyen p50/p95 de CPU y GPU por cuadro, captura de frame, comparación de imagen ni inspección de cambios de cámara. Cierra P0 después de revisar capturas equivalentes de día/noche, reposo/movimiento y anotar defectos visibles. En la captura manual conserva resolución, encuadre, perfil de luz y estado de historia.

Este es un instrumento de línea base de desarrollo para la escena local. No estima paridad con RAGE/Unreal ni rendimiento en otro hardware.
