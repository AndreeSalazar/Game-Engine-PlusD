# Perfil reproducible de la escena Costa

## Carril P0

| Campo | Definición |
| --- | --- |
| Qué hace | Compila la app Vulkan ash y recorre la escena Costa con entrada determinista, validación y temporizadores Vulkan. |
| Qué consume | `projects/Costa PlusD/Assets/Paseo.scene.json`, ciclo de luz de Costa, binario `plusd-vulkan`, cargador/driver Vulkan y equipo local. |
| Qué entrega | Logs y JSON por perfil con commit, OS, adaptador, driver, resolución, CPU de proceso, pico de memoria, tiempos GPU por pase y mensajes de validación. |
| Por qué existe | Fija una comparación verificable antes de aumentar el coste visual y evita confundir compilación, CPU, GPU y espera de presentación. |
| Archivos dueños | `tools/profiling/plusd-profile.ps1`, `src/bin/plusd-vulkan.rs`, esta guía, `docs/ROADMAP.md` y `projects/Costa PlusD/ESTADO_COSTA.md`. |
| Prueba de salida | Ejecutar el perfil y revisar los logs JSON; verificar 0 mensajes de validación, cuadros completos, tiempos GPU disponibles y capturas visuales manuales comparables. |

## Ejecución

Desde la raíz del repositorio, en PowerShell:

```powershell
.\tools\profiling\plusd-profile.ps1
```

El valor predeterminado compila con Cargo offline y ejecuta dos perfiles Vulkan: día soleado a las 16:00 e iluminación nocturna soleada a las 21:00. Cada perfil mide 600 cuadros útiles a 1280 × 720 y presenta 60 cuadros extra para drenar consultas GPU pendientes (660 presentados). El replay del Paseo avanza la cámara/personaje de forma fija al inicio y deja la mayor parte de la captura quieta para que haya ventanas comparables. La ventana del motor se muestra durante la captura.

Opciones:

```powershell
.\tools\profiling\plusd-profile.ps1 -Lighting day
.\tools\profiling\plusd-profile.ps1 -Lighting night -Frames 1200
.\tools\profiling\plusd-profile.ps1 -Reference2x
.\tools\profiling\plusd-profile.ps1 -StaticHistory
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


## Corrección AO guiada por material y captura

| Campo | Definición |
| --- | --- |
| Qué hace | Mantiene el kernel espiral estable y limita la intensidad AO según el material del fragmento. |
| Qué consume | G-buffer de profundidad/normales, resolución y el ID de material que ya escribe Costa. |
| Qué entrega | AO completo para escenario sólido; pesos 0,55 tela, 0,35 piel, 0,25 ojos y 0,08 cintas de cabello. |
| Por qué existe | El AO aleatorio por píxel produjo moteado visible en la captura de Mandy; las cintas finas tampoco deben recibir la misma oclusión que el muelle sólido. |
| Archivos dueños | `GPU/VULKAN/plusd-vulkan/shaders/scene/oclusion.glsl`, `scene/compose.frag`, README del shader y estado Costa. |
| Prueba de salida | Compilar Vulkan, registrar día/noche con validación y comparar a simple vista el compuesto y el diagnóstico AO. La captura visual posterior al arreglo sigue pendiente. |

### Variante de muestreo rechazada

El experimento de 16 direcciones rotadas por píxel (`20261205-210444Z`) pasó la validación pero produjo punteado en piel/ropa en la captura nocturna. Se retiró la rotación, no se debe tratar como el kernel activo. Las cifras son de una ejecución separada y el tiempo de composición incluye SSR, rebote, SSS, historial y bloom:

| Luz | Composición P0 | Variante rotada | Cambio | Suma de pases P0 → variante |
| --- | ---: | ---: | ---: | ---: |
| Día, 16:00 | 1,153 ms | 1,334 ms | +0,181 ms (+15,7 %) | 24,207 → 24,211 ms |
| Noche, 21:00 | 1,179 ms | 1,361 ms | +0,182 ms (+15,4 %) | 23,921 → 24,308 ms |

### Perfil del arreglo activo

Evidencia: `No incluye/Perfiles Vulkan/20261205-211617Z/`. La variante actual terminó 660 cuadros por perfil, con diez ventanas GPU y cero mensajes de validación:

| Luz | Sombras | Escena | Composición/historial | Suma de los tres pases |
| --- | ---: | ---: | ---: | ---: |
| Día, 16:00 | 10,644 ms | 11,259 ms | 0,659 ms | 22,562 ms |
| Noche, 21:00 | 11,222 ms | 12,340 ms | 1,170 ms | 24,732 ms |

El AO activo vuelve a 12 muestras de espiral dorada, con la misma orientación de baja discrepancia y sin hash por píxel. `materialAmbientVisibility` aplica pesos provisionales a partir de los IDs del actor; al importar mapas AO por píxel, esos datos deben reemplazar los pesos fijos. La difusión SSS de piel sigue separada, con 16 muestras y radios de 4/12 mm.

La escena nocturna tiene focos configurados en RGB cálido `(1.0, 0.43, 0.18)` y un piso de relleno de cielo de 0,22. Eso explica el baño naranja y el contraste general; no es ruido de compilación. La lectura visual final todavía requiere comparar una captura nueva.

Para revisar en PowerShell desde la raíz del motor:

```powershell
$env:PLUSD_CICLO_LUZ = '1'
$env:PLUSD_CICLO_LUZ_INDICE = '7' # día; 11 = noche
cargo run --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan -- --costa 'projects/Costa PlusD/Assets/Paseo.scene.json'
```

Pulsa F6 seis veces desde “Compuesto” para ver “Oclusión ambiental”. F6 sigue recorriendo las vistas “Luz difusa” y “Piel sin difusión”. La app no guarda capturas automáticamente.
