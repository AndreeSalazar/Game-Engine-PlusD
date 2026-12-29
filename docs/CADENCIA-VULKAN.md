# PlusD Vulkan · Presupuesto para 60 Hz

El objetivo es que la cámara, el combate y la lluvia conserven su respuesta durante el movimiento. Un cuadro dispone de 16,67 ms a 60 Hz. Para detectar tirones interesa cuántos intervalos superan ese tiempo, cuánto tarda el 1 % más lento y dónde espera la aplicación.

## Repetir la medición

Para el encuentro voxel en alta a 1920 × 1080, consultar la [comparación de profundidad y memoria](PROFUNDIDAD-VOXEL.md). Las cifras anteriores a ese cambio se conservan como referencia histórica.

Desde PowerShell 7, en la raíz del motor y con la ruta de un proyecto de Costa con luz de mundo en `$proyecto`, ejecutar primero el lanzador. Cerrar la ventana al comprobar la escena si se omite el límite de cuadros. El perfilador espera el destino Cargo habitual en `target/release`.

```powershell
$env:PLUSD_VK_FRAMES='24'
pwsh -NoProfile -File tools/plusd.ps1 -Offline -Backend ash -Run -Release -Project $proyecto
if ($LASTEXITCODE) { throw 'Falló la verificación del motor' }
$env:PLUSD_VK_FRAMES=$null
& ./tools/profiling/plusd-frame-pacing.ps1 -Project $proyecto -Encounter -Modes software,raster -Blocks 60
& ./tools/profiling/plusd-frame-pacing.ps1 -Project $proyecto -Encounter -Modes raster,software -Resolutions 1600x900,1920x1080 -Blocks 12
```

El lanzador conserva formato, Clippy y pruebas. La opción `-Release` selecciona el binario optimizado para la ejecución ash. Los controles de CPU siguen en los perfiles habituales. Repetir con y sin `-Encounter` para separar la cámara inicial del recorrido automatizado. Mantener el mismo contenido, calidad, controlador, procesos de fondo y alimentación. Alternar el orden de los modos para controlar el calentamiento. Las rutas de encuentro avanzan por cuadro simulado. Comparar duraciones iguales en cuadros. Una prueba corta y una larga pueden incluir tramos diferentes.

Cada proceso usa una ventana física de captura, sin bordes, entrada fija y sin límite del motor. No activa capas de validación ni guardado local. Los informes y registros se conservan en `No incluye/FramePacing`. El perfilador rechaza cambios de tamaño, cambio de hash del ejecutable, manifiesto o escena, ausencia del modo pedido o recuento incorrecto. Los hashes de esos tres archivos no cubren assets externos. Registrar una revisión de contenido aparte si los assets cambian.

## Lectura del informe

- `PLUSD_FRAME_PACING=1` requiere entre 122 y 100.000 cuadros. Mide de un inicio de redibujado al siguiente. Descarta 120 cuadros, recoge 60 intervalos por bloque y utiliza un último comienzo para cerrar la muestra. El promedio de FPS divide intervalos entre segundos. Los percentiles usan rango más próximo y `overBudget` cuenta los intervalos mayores que 1/60 s.
- `prepareP95` incluye preparación y esperas durante la actualización de la escena. `fenceP95` mide las llamadas de espera de valla en esa fase. `remainderP95` se calcula restando la espera de cada muestra antes de ordenar. Puede contener trabajo de controladores y otras esperas. `drawFenceP95` mide las esperas durante el dibujo. Los percentiles no se suman. El resultado describe la cadencia de la aplicación, sin medir el instante de barrido del monitor.
- `shadowMs`, `sceneMs` y `composeMs` son medias de marcas de GPU por bloques de 60 tras dos bloques de calentamiento. El mapa local ya está incluido en sombras. CPU y GPU se solapan. Sumar el tiempo de espera a los pases contaría parte del trabajo dos veces.
- `passesMs` desglosa esos tres totales en preparación, sol, foco, reflejo planar, escena principal, composición e historial. El informe exige los siete datos por bloque. Usar el ejecutable y el perfilador de la misma revisión. La [guía del grafo Vulkan](GRAFO-VULKAN.md) explica qué mide cada intervalo.
- La línea histórica `wall_seconds` incluye trabajo inicial desde el primer redibujado. Separar el primer arranque, la carga de recursos y la compilación de pipelines de la prueba sostenida. Validar el ciclo de ventana y los diagnósticos de luz aparte, sin tomar sus FPS como medida de juego.

## Cambios y costes

**Reflejos de mundo.** El BVH estático de la capa usa una estimación por área de superficie en doce grupos por eje. Para cada corte se estima el área de cada caja multiplicada por su número de triángulos. Separar una fachada grande de muchos objetos próximos reduce visitas a ramas superpuestas. Construir el árbol cuesta más trabajo al cargar. Centros coincidentes o 24 niveles de partición espacial devuelven el corte a la mediana. El visor conserva su orden previo. Se mantienen cuatro triángulos por hoja como máximo, el recorrido de 32 m, el presupuesto de 384 nodos y el respaldo de pantalla. Cambiar el orden puede alterar qué rayos terminan dentro del presupuesto. Comparar `ray-hit` junto con el color final y revisar bordes en movimiento.

**Capas dinámicas.** Hay un envío en vuelo. Al reemplazar una malla se retienen sus buffers en el terreno hasta que la valla confirma la finalización del envío previo. Se pueden solapar las demás preparaciones con el dibujo anterior. La cola admite hasta 16 mallas y 24 MiB de datos nominales de vértices e índices. Las asignaciones reales incluyen alineación y metadatos. Al llegar al límite se espera antes de retirar. Las capas vinculadas a descriptores de luz o visibilidad conservan la espera inmediata. Una futura ampliación a varios envíos simultáneos necesita asociar cada recurso con la valla de su último uso.

## Siguientes tareas y criterios de salida

| Orden | Trabajo y dueño | Comprobación que permite avanzar |
|---|---|---|
| 1 | Separar coste de inicio, carga de voxel y creación de pipelines en la aplicación y el backend. | Registrar cinco arranques en frío y cinco calientes. Medir tiempo a primera imagen y a primer control, y comprobar recuperación al faltar la caché. |
| 2 | Aislar los materiales húmedos y el aporte de los rayos dentro de la escena principal. El perfilador ya separa reflejo planar, escena, composición e historial. | Mantener fija la cámara, comparar interior, calle lluviosa y horda. Alternar raster y software con el mismo número de cuadros por resolución. |
| 3 | Evaluar trazado a resolución parcial solo en superficies húmedas con reconstrucción por profundidad y normal. | Comparar con rayos completos. Examinar bordes de manos, charcos finos, rótulos, desoclusiones, giros y cortes de cámara. Mantener la ruta completa seleccionable. |
| 4 | Estudiar dispersión volumétrica a media resolución con reconstrucción bilateral y rechazo temporal. | Revisar haces bajo techo, siluetas, lluvia y parpadeo de focos. Rechazar halos detrás de geometría próxima y rastros al girar. |
| 5 | Revisar invalidación de sombras estáticas y objetos en movimiento por cascada. | Mover cámara, sol y actores por separado. Comprobar transiciones, contacto, ausencia de duplicados y coste de mapa local. |
| 6 | Evaluar resolución interna adaptable conservando interfaz a tamaño nativo. | Añadir histéresis y límites de escala solo tras medir los pases. Publicar resolución interna y de salida por separado. Verificar reinicio del historial al redimensionar. |
| 7 | Probar estabilidad en recorridos prolongados con escenas y carga heterogéneas. | Tres repeticiones por modo, 3.600 intervalos por toma, más una sesión de diez minutos. Objetivo inicial p95 ≤ 16,67 ms y p99 ≤ 20 ms. Registrar máximos, cuadros fuera de presupuesto, memoria, temperatura y errores de validación. |

Estos son criterios de trabajo. Cumplirlos en una escena no certifica todas las partidas ni todos los adaptadores. La prueba estricta de 60 sostenidos exige además cero intervalos por encima del presupuesto en el recorrido declarado.

Ver [Luz de mundo](LUZ-DE-MUNDO.md) para modos y vistas de diagnóstico.
