# Profundidad voxel y memoria de entrada en Vulkan

El objetivo de esta revisión es reducir el trabajo oculto por la superficie frontal en el encuentro de VOID WORLD. Una cámara puede ver una pared mientras una luz proyecta la sombra de un personaje detrás de ella. La visibilidad se decide para cada vista.

## Qué cambia en el dibujo

1. Durante la carga, [Mesh](../GPU/VULKAN/plusd-vulkan/src/scene.rs) comprueba todos los vértices. Admite pintura sólida 9, emisión 436 y PBR 437 sin cintas. Agua, cielo, pelo, vegetación, recortes y materiales desconocidos conservan su ruta habitual. Una mezcla incompatible excluye la malla completa.
2. [Pipeline](../GPU/VULKAN/plusd-vulkan/src/pipeline/mod.rs) usa la cámara principal, el mismo shader de vértices, las mismas ventanas de índices y el mismo D32. Solo las mallas directas, visibles y admitidas escriben la profundidad previa. La prepasada carece de shader de fragmentos y de escrituras de color. El coste añadido incluye transformar de nuevo esos vértices.
3. La prepasada empuja ligeramente el límite hacia el fondo con factor de sesgo constante +2. El dibujo de color conserva el orden y la comparación estricta `LESS`. Así se evita que la superficie frontal se rechace a sí misma y se respeta el orden de desempate coplanar. Los fragmentos casi coincidentes pueden todavía ejecutar trabajo. Las muestras de derivadas de píxeles vecinos también pueden requerir trabajo auxiliar.
4. En modo software, [terrain.frag](../GPU/VULKAN/plusd-vulkan/shaders/scene/terrain.frag) compila una variante para esos tres materiales con pruebas tempranas. Conserva el sombreado, la lluvia, las sondas, el atlas y los rayos. Se vuelve al pipeline general para el dibujo indirecto. Las cascadas, el foco local, la reflexión planar y el BVH conservan la geometría que necesitan, incluso detrás de la primera superficie.
5. El coste del paso previo se incluye en `scene`. Todos los pases se miden con el [mismo contrato de siete intervalos](GRAFO-VULKAN.md).

## Dónde se guardan los datos

[MemoryInfo](../GPU/VULKAN/plusd-vulkan/src/memory/mod.rs) busca para vértices, índices y almacenamiento una memoria compatible que reúna `DEVICE_LOCAL`, `HOST_VISIBLE` y `HOST_COHERENT`. En la RTX 3060 de prueba el primer tipo compatible era el 3 y el preferido fue el 5, con un heap de 214 MiB. Esa cifra indica capacidad total. El espacio libre varía. El motor filtra por tamaño, bits permitidos y propiedades. Si la asignación local se agota o falla el mapeo, libera el intento antes de reintentar una vez en otro tipo coherente compatible. Las transferencias y las lecturas de capturas mantienen la selección ordinaria.

Al probar la reconstrucción en debug apareció un desbordamiento de pila en Windows. Cada imagen guardaba por valor la tabla de funciones de ash. Ahora se aloja en un `Box` por imagen. El coste se paga al crear los destinos. Se conserva la propiedad y la destrucción de cada recurso.

## Repetir la comparación

Usar PowerShell 7 desde el motor con la ruta del proyecto en `$proyecto`. Para jugar, `PLUSD_BORDERLESS=1920x1080` pide píxeles físicos, ventana activa centrada en el monitor principal y sin bordes. Elegir un tamaño que quepa en el monitor. El acceso privado **Jugar 1080p con rayos.cmd** conserva el menú y los ajustes de la partida. Sin esa variable sigue disponible la ventana redimensionable.

```powershell
$env:PLUSD_VK_FRAMES='48'
$env:PLUSD_LIGHTING='software'
$env:PLUSD_BORDERLESS='1920x1080'
pwsh -NoProfile -File tools/plusd.ps1 -Offline -Run -Release -Backend ash -Project $proyecto
if ($LASTEXITCODE) { throw 'Revisar el lanzador' }
$env:PLUSD_BORDERLESS=$null
& ./tools/profiling/plusd-frame-pacing.ps1 -Project $proyecto -Encounter -Modes software,raster -Resolutions 1920x1080 -Blocks 30
```

El perfilador limpia las variables de diagnóstico y usa el reloj real. Para aislar variantes con reloj de render fijo, ejecutar directamente el binario ya verificado.

```powershell
$env:PLUSD_VK_ENTRADA_FIJA='1'
$env:PLUSD_GPU_TIMINGS='1'
$env:PLUSD_FRAME_PACING='1'
$env:PLUSD_VK_ENCUENTRO='1'
$env:PLUSD_COMPARAR_PASEO='1'
$env:PLUSD_VK_FRAMES='841'
& ./target/release/plusd-vulkan.exe --project $proyecto --resolution 1920x1080 --max-fps 0
```

Para los controles, definir las variables de la tabla antes del comando directo. Quitarlas con `$null` al finalizar. Su presencia activa el diagnóstico. Las capturas se obtienen en ejecuciones aparte con `PLUSD_VK_CAPTURA_PNG` y el número de cuadro en `PLUSD_VK_FRAMES`.

## Resultados del 29 de diciembre de 2026

Windows, NVIDIA GeForce RTX 3060, Vulkan 1.4.341, controlador informado por ash 2559967232, Release, 1920 × 1080, alta, lluvia, reflejos planares y BVH software con 37.740 triángulos. El caso privado usa el encuentro automatizado. La cadencia es la de la aplicación sin limitador. Las pruebas excluyen arranque y 120 cuadros de calentamiento. Las medias GPU usan los bloques de 60 cuadros posteriores. Las capturas y la validación van aparte.

### Reloj fijo y 720 intervalos

| Configuración | FPS | Escena GPU ms | Sol GPU ms | Composición GPU ms | p95 ms | Tardíos |
|---|---:|---:|---:|---:|---:|---:|
| Base `c9834f6` | 47,39 | 10,728 | 2,831 | 5,399 | 24,883 | 719 |
| Memoria y dibujo originales, `PLUSD_HOST_BUFFERS` y `PLUSD_NO_PREPASS` | 46,16 | 10,960 | 2,860 | 5,600 | 26,186 | 719 |
| Memoria preferida, `PLUSD_NO_PREPASS` | 55,56 | 10,520 | 0,327 | 5,649 | 22,815 | 501 |
| Memoria y profundidad, `PLUSD_NO_ATLAS_SHADER` | 74,18 | 5,824 | 0,325 | 5,788 | 17,178 | 62 |
| Las tres mejoras | 76,14 | 5,001 | 0,328 | 6,182 | 16,494 | 27 |
| Binario final instalado | 74,10 | 5,048 | 0,324 | 6,383 | 16,676 | 37 |

Las cuatro filas intermedias comparan variantes del mismo ejecutable de investigación antes de la protección por capacidad de heap y del cambio de ventana. Las filas primera y última comparan las versiones completas. El valor histórico de 10,94 ms venía de otra ejecución. La inversión simple del orden de dibujo dio 43,51 FPS y se descartó.

El coste principal bajó aproximadamente un 53 %. La composición subió en esta comparación y es el siguiente pase a aislar. Revisar por separado lluvia, integración volumétrica, rebote y filtrado temporal con las mismas capturas. La memoria local benefició sobre todo a las sombras. Los tiempos de CPU y GPU se solapan.

### Imagen y límites

Se compararon los canales RGB de 2.073.600 píxeles por captura. En el cuadro 181 cambiaron 75 píxeles. Un píxel superó 2 niveles y la diferencia máxima fue 4 sobre 255. El cuadro 541 coincidió en todos los canales RGB. Se conservaron la resolución, los parámetros de calidad y el número de muestras. Estas dos vistas acotan la comprobación visual. Queda por ampliar la cobertura a cámaras rasantes y otras GPU.

### Reloj real

En 1.800 intervalos, software dio 79,28 FPS con p95 de 16,229 ms, p99 de 17,208 ms y 50 tardíos. Raster dio 77,08 FPS con p95 de 16,866 ms, p99 de 18,049 ms y 117 tardíos. El reloj de render y las cargas de fondo pueden variar entre tomas. No se deduce una ventaja general de software frente a raster de esta pareja.

Se repitió el modo software con `-Blocks 60 -Modes software -Resolutions 1920x1080 -Encounter`. Cada toma contiene 3.600 intervalos.

| Toma | FPS | p95 ms | p99 ms | Máximo ms | Tardíos | Escena GPU ms | Composición GPU ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | 82,66 | 16,063 | 17,293 | 23,15 | 78 | 4,6368 | 5,7081 |
| 2 | 85,63 | 15,669 | 16,793 | 23,455 | 43 | 4,3267 | 5,5225 |
| 3 | 83,04 | 16,303 | 17,405 | 29,992 | 114 | 4,4761 | 5,7727 |

Los tres p95 quedaron bajo el presupuesto. Hubo 235 intervalos tardíos de 10.800. Sigue pendiente el criterio estricto de cero tardíos y la prueba de diez minutos de [cadencia](CADENCIA-VULKAN.md). El registro puntual de temperatura entre tomas fue de 58 a 79 °C. No es una medición continua.

## Evidencia local

SUPER GRAFO registró 735 archivos, 500 enlaces, 38 consumidores directos y 24 indirectos. El análisis automático no vinculó las pruebas ni los includes GLSL. Se inspeccionaron las variantes de build.rs, la selección de mallas y los consumidores del D32. Verificación de estructura, formato, Clippy, 248 pruebas ash, 152 en el control WGPU, ventana con dos tamaños y minimización, validación Vulkan y lanzamiento Release con el proyecto privado. El respaldo se ejercitó seleccionando el primer tipo compatible. No se indujo agotamiento físico de VRAM.

El comparador y los registros locales se guardan en `No incluye/M05-1080` y el análisis en `No incluye/Grafo/20261229-115723-690`. El juego y su contenido permanecen fuera del repositorio.
