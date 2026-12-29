# PlusD · Grafos, autoridad y presupuesto de renderizado

## Tres preguntas distintas

| Herramienta | Pregunta que resuelve | Estado |
|---|---|---|
| SUPER GRAFO | ¿Qué consumidores, archivos y pruebas hay que revisar cuando cambia una fuente? | Auditoría opcional del repositorio. Conserva referencias y decisiones entre sesiones. |
| Grafo de pases | ¿Qué trabajos producen la imagen y qué recursos deben existir antes de cada lectura? | Primera versión en ash. Orden fijo de grabación, una cola gráfica, selección de pases opcionales y siete intervalos GPU. |
| Grafo de tareas de CPU | ¿Qué trabajos independientes se pueden preparar en paralelo y cuándo se necesita cada resultado? | Propuesta para laboratorio. La retirada diferida de mallas ya permite solapar trabajo, pero aún falta un planificador general. |

El proyecto define el contenido, la cámara y las preferencias de calidad. La aplicación resuelve los ajustes. El backend posee las imágenes, las consultas y las vallas. SUPER GRAFO permite revisar estas fronteras sin intervenir en la partida. El motor se puede compilar sin la herramienta y sin el proyecto privado.

## Orden de un cuadro Vulkan

El [plan de pases](../GPU/VULKAN/plusd-vulkan/src/present/graph.rs) recorre las dependencias en sentido inverso desde la publicación del historial. Trabaja sobre una máscara de siete bits sin reservar memoria por cuadro. Rechaza dependencias propias o hacia un productor posterior. [La grabación](../GPU/VULKAN/plusd-vulkan/src/present/passes.rs) conserva el orden de una cola gráfica y las transiciones explícitas de Vulkan.

```mermaid
flowchart LR
    P[Preparación] --> S[Cascadas solares]
    P --> L[Foco local]
    P --> E[Escena principal]
    S --> E
    L --> E
    S --> R[Reflejo planar]
    L --> R
    R --> C[Composición]
    E --> C
    H0[Historial anterior] --> C
    C --> H1[Guardar nuevo historial]
    E --> H1
    C --> O[Presentación]
```

Las flechas representan dependencias, sin prometer ejecución simultánea. Una sombra solar reutilizable se importa de la caché. El foco y el reflejo planar son opcionales. Se verifica la elegibilidad de las sombras en `shadow_cache.rs`. El plano requiere un destino, un pipeline, una cámara por encima del agua y los efectos activos. El plan lo omite en las vistas 6, 8, 13, 16, 25 y 29 porque el shader de composición termina antes de leer su textura. Una vista nueva conserva el trabajo por defecto. Antes de cambiar esos identificadores hay que revisar [compose.frag](../GPU/VULKAN/plusd-vulkan/shaders/scene/compose.frag) y repetir la comparación de imágenes.

El reflejo planar de agua y los rayos de software sobre suelo húmedo tienen costes distintos. Los rayos se ejecutan dentro de la escena principal. El tiempo de ese intervalo incluye materiales, geometría y luces. Para aproximar el coste incremental de los rayos, comparar raster y software manteniendo el resto de entradas. El tiempo de composición también puede cambiar porque al acertar un rayo se evita parte del trabajo en pantalla.

## Qué mide cada intervalo

| Campo de `passesMs` | Trabajo medido | Suma de compatibilidad |
|---|---|---|
| `prepare` | Actualización de uniformes, visibilidad y entradas del cuadro en la cola GPU. | Sombras |
| `sun` | Cascadas y reutilización de mapas de profundidad. | Sombras |
| `spot` | Profundidad del foco local cuando está activo. | Sombras |
| `planar` | Cámara reflejada o preparación del destino cuando se omite. | Escena |
| `scene` | Profundidad previa de vóxeles opacos y dibujo principal en HDR, normales, movimiento y luz, incluidos los rayos de mundo si se solicitan. | Escena |
| `compose` | Composición, iluminación en pantalla, efectos atmosféricos y partículas. | Composición e historial |
| `history` | Copia de HDR y geometría para el cuadro siguiente. | Composición e historial |

El [temporizador](../GPU/VULKAN/plusd-vulkan/src/present/timer.rs) escribe ocho marcas si se solicita `PLUSD_GPU_TIMINGS` y el adaptador admite marcas de tiempo. Los intervalos opcionales mantienen su posición aunque solo registren una transición o el coste de la medición. El perfilador comprueba que los siete sumandos coincidan con los tres totales anteriores dentro del error de redondeo por bloque. La lectura detallada de cuatro componentes y la de tres siguen consumiendo la misma muestra. El presupuesto de 16,67 ms se contrasta con la cadencia completa de la aplicación. No sumar las esperas CPU a las marcas GPU.

La [prepasada voxel](PROFUNDIDAD-VOXEL.md) comparte el D32 de `scene`. No crea un destino nuevo ni consume una marca adicional. Las cámaras de sombra y planar conservan sus propias pruebas de visibilidad. La intersección secundaria sigue consultando el BVH completo.

## Procedimiento de auditoría

En PowerShell 7 desde la raíz, con SUPER GRAFO ya compilado, ejecutar lo siguiente.

```powershell
.\tools\profiling\plusd-grafo.ps1 -GrafoRoot '..\SUPER GRAFO'
.\tools\validation\source-limits-test.ps1
.\tools\plusd.ps1 -Offline -StructureOnly
```

El informe local contiene la revisión, las huellas de las fuentes, sus líneas físicas y los resultados de resumen, arquitectura, impacto y pruebas afectadas. Revisar recortes, advertencias y rutas sin enlaces. Las referencias de compilación pueden no aparecer en el índice. Completar la auditoría con `git grep`, los módulos Rust, el [compilador de shaders](../GPU/VULKAN/plusd-vulkan/build.rs), las pruebas incrustadas y [la verificación de GPU](CADENCIA-VULKAN.md). La revisión de Git y las huellas de las fuentes seleccionadas permiten distinguir una edición local del estado confirmado.

### Reproducción visual

En una terminal dedicada, con `$proyecto` apuntando a un escenario compatible con encuentro, luz de mundo y BVH, guardar la misma toma antes y después del cambio. Cambiar el nombre de salida para la segunda toma.

```powershell
$env:PLUSD_LIGHTING='software'
$env:PLUSD_VK_VALIDATION='1'
$env:PLUSD_VK_ENTRADA_FIJA='1'
$env:PLUSD_VK_ENCUENTRO='1'
$env:PLUSD_COMPARAR_PASEO='1'
$env:PLUSD_VK_FRAMES='181'
[void][IO.Directory]::CreateDirectory((Join-Path $PWD 'No incluye'))
$env:PLUSD_VK_CAPTURA_PNG=Join-Path $PWD 'No incluye/antes.png'
.\tools\plusd.ps1 -Offline -Run -Release -Backend ash -Project $proyecto
Get-FileHash -LiteralPath $env:PLUSD_VK_CAPTURA_PNG
```

Repetir con `PLUSD_SHADOW_STAGE=ray-hit` y otro nombre de archivo. La entrada fija bloquea controles, el encuentro define las acciones y `PLUSD_COMPARAR_PASEO` elige el reloj reproducible del renderer. La lluvia puede cambiar con el reloj de pared incluso con controles fijos. Comparar hashes en una misma configuración y revisar divergencias. Para medir rendimiento usar una terminal nueva y el perfilador, sin capturas ni validación.

## Criterio para crecer

1. **Calidad visual.** Elegir un efecto y su función perceptual. Probar lluvia sobre suelo rugoso, bordes del personaje, reflejos que salen del encuadre y cambios bruscos de cámara. Rechazar el cambio si ahorra tiempo a costa de rastros, pérdida de silueta o parpadeo injustificados.
2. **Recursos.** Antes de añadir otra cola o varios cuadros en vuelo, identificar el último lector de cada buffer, el propietario de la señal y la recuperación ante recreación de superficie. La cola de retirada actual presupone un solo envío en vuelo.
3. **CPU.** Probar primero una tarea pura, por ejemplo preparar un lote de geometría con una instantánea inmutable. Comparar un trabajador y dos con el recorrido serial, registrar el coste de copiar y esperar, comprobar igualdad de resultados y descartar el trabajo obsoleto si el sector cambió. Vulkan sigue siendo dueño de la entrega.
4. **Motor y juego.** Las identidades de criaturas y los motivos narrativos viven en el proyecto. Las decisiones genéricas de visibilidad, memoria, tiempos y calidad pertenecen al motor. Una optimización de representación debe conservar las consecuencias jugables fuera de cámara.

Las referencias conceptuales son la [presentación de FrameGraph de Frostbite](https://www.gdcvault.com/play/1024612/FrameGraph-) y la [documentación del Render Dependency Graph de Epic](https://dev.epicgames.com/documentation/unreal-engine/render-dependency-graph-in-unreal-engine?lang=en-US). En PlusD siguen pendientes la generación automática de barreras, la asignación compartida de imágenes transitorias y la programación entre colas.
