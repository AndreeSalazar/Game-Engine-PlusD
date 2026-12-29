# Perfiles graficos Vulkan v0.2

El proyecto puede conservar el contrato anterior (`window_size`, `max_fps`,
`surface_quality`) o declarar un perfil opt-in en `ProjectSettings/Project.json`:

```json
"graphics": { "preset": "balanced", "window_size": [1920, 1080], "max_fps": 60 }
```

`window_size` es el tamano logico inicial de la ventana, no una escala de render;
el tamano fisico efectivo depende del DPI/sistema de ventanas. Los presets son
presupuestos de arranque, no deteccion automatica del hardware ni garantias FPS.

| preset | ventana logica | max_fps | superficie | reflejo planar solicitado |
|---|---|---:|---|---|
| performance | 1280x720 | 60 | standard | no |
| balanced | 1600x900 | 60 | standard | si |
| high | 1920x1080 | 60 | high | si |
| ultra | 2560x1440 | 60 | high | si |

`surface_quality` usa la ruta anterior de superficies (el modo `high` permite
el atlas de materiales cuando el contenido lo tiene; `standard` baja la capa
PBR 437 a color de vertice). Materiales constantes 438 y mallas sin atlas pueden
verse iguales en ambos modos. El reflejo planar solo se asigna cuando existe
una superficie de agua coplanar en la malla. No se implementan DLSS, FSR,
ray tracing de hardware, LOD automatico, perfiles de sombras o cambios en vivo.
Ultra se distingue de High por la ventana inicial, no por una tecnica adicional.

## Uso/precedencia

El contrato legado se valida igual que antes. Un perfil seleccionado establece
sus cuatro valores predeterminados; `graphics.window_size`, `graphics.max_fps`,
`graphics.surface_quality`, `graphics.planar_reflections` son ajustes explicitos
que prevalecen sobre cualquier preset. Los argumentos de arranque prevalecen
sobre esos ajustes del manifiesto. Elegir otro preset por CLI no descarta los
ajustes explicitos del manifiesto. Se mantienen las variables diagnosticas:
`PLUSD_MAX_FPS` tiene prioridad final y `PLUSD_VK_SIN_REFLEJO_PLANAR` desactiva
el planar por presencia. En escenas sin `graphics` y sin argumentos se conserva
el comportamiento anterior.

```
plusd-vulkan.exe --inspect-project . --preset high --resolution 1920x1080 --max-fps 60
plusd-vulkan.exe --project . --preset performance --planar-reflections false
```

Opciones validas: `--preset performance|balanced|high|ultra`,
`--resolution ANCHOxALTO` (320x240 a 7680x4320),
`--max-fps N` (0 o 15..240), `--surface-quality standard|high`,
`--planar-reflections true|false`. Se rechazan valores invalidos, claves JSON
no soportadas y opciones repetidas/desconocidas. No se escribe el manifiesto al
usar argumentos. Los perfiles persistentes se editan al preparar un nuevo
paquete; no se debe alterar un paquete QA ya inventariado y verificado.

La inspeccion CPU y el arranque registran `graphics` efectivo y el backend
muestra el tamano fisico cuando crea la ventana. `gpu_measured:false` en
inspeccion significa que no se ha medido el hardware. La seleccion planar se
consume antes de cargar la escena y se conserva al redimensionar. Un perfil no
sustituye el control de los flags de diagnostico de sombras/streaming.

## Carril CFG02

- Consume: manifiesto, ajustes de inicio y flags diagnosticos existentes.
- Entrega: perfil explicito aplicado al proyecto y a la asignacion del planar.
- Dueños: `src/vulkan/graphics.rs`, `project.rs`, `session.rs`, bin Vulkan y
  `GPU/VULKAN/plusd-vulkan/src/present{.rs,/upload.rs}`.
- Prueba: estructura, Clippy y suites ASH/WGPU; inspeccion CPU de proyecto real
  con combinaciones de argumentos y errores; GPU/ventana a cargo del carril de contenido.

### Evidencia Windows

- `tools/plusd.ps1 -Offline -StructureOnly`: aprobado.
- ASH: 217 pruebas; WGPU: 149; formato y Clippy aprobados. Release compilada.
- `--inspect-project projects/Zona Cero` valida los cuatro perfiles y el legado:
  1280x720 high/0 FPS para legado, los cuatro valores de la tabla para presets.
  Override CLI de Ultra a 1920x1080/75/standard y planar true, con las variables
  diagnosticas de FPS=0 y sin planar, termina en 1920x1080/0/standard/no.
  `--project ... --max-fps 241` y preset repetido retornan 1 antes de abrir ventana.
- Todas estas inspecciones son CPU. Falta la medicion de los presets en GPU.