# Luz de mundo en PlusD

Para medir intervalos completos, percentiles, esperas de valla y recorridos prolongados en release, consultar [Cadencia Vulkan](CADENCIA-VULKAN.md).

## Alcance

Costa activa esta ruta al cargar una capa estática `.vxl` con material PBR 437 y su atlas. El objetivo es conservar la lectura del suelo bajo lluvia y recuperar emisores que desaparecen del encuadre. El proyecto sigue siendo dueño de las luces, la geometría y el clima. La aplicación selecciona el modo y el backend Vulkan conserva los recursos. WGPU y DX12 quedan fuera de este cambio.

| PLUSD_LIGHTING | Trabajo en GPU |
| --- | --- |
| `classic` | Cascadas centradas, reflejos analíticos y rebote en pantalla de referencia. |
| `raster` (predeterminado) | Adelanta las cascadas, integra la luz en el aire y recupera reflejos de superficies mojadas con historial. |
| `software` | Añade intersecciones de rayos contra la capa estática en el fragment shader. Al fallar una consulta conserva el entorno y permite la búsqueda en pantalla. |

En PowerShell 7, desde la raíz del motor y con la ruta de tu proyecto en `$proyecto`:

```powershell
$env:PLUSD_LIGHTING='software'
$env:PLUSD_VK_VALIDATION='1'
pwsh -NoProfile -File tools/plusd.ps1 -Offline -Backend ash -Run -Project $proyecto
```

Para reproducir capturas fija `PLUSD_VK_ENTRADA_FIJA=1`, `PLUSD_VK_FRAMES=24` y una ruta PNG absoluta en `PLUSD_VK_CAPTURA_PNG`. Selecciona un pase por proceso mediante `PLUSD_SHADOW_STAGE`. Quita las variables al volver a jugar. Para las pruebas de ventana usa una terminal nueva.

| Pase | Qué comprueba |
| --- | --- |
| `cascades` | Cobertura cercana naranja, intermedia verde, lejana azul y fundidos. |
| `directional`, `local-shadow`, `ambient` | Visibilidad de la luz principal, del foco y oclusión ambiental. |
| `volume` | Dispersión amplificada, hasta la primera superficie o 72 m. |
| `bounce` | Rebote difuso en pantalla amplificado. |
| `reflections` | Aporte de reflejos en pantalla antes del tono. |
| `ray-hit` | Cobertura del material con impacto completo en el BVH. |
| `history` | Peso temporal aceptado para el receptor BVH en verde y para el impacto en pantalla en azul. Debe comenzar negro. |

## Contrato gráfico y costes

- **Sol.** Se reutilizan los tres mapas de radios 16, 64 y 128 m. El centro avanza un 24 % del radio en la dirección de cámara proyectada al plano de luz. Se redondea después al texel. Cada receptor consume el mismo desplazamiento que el generador de profundidad. El canal W de los dos primeros paquetes indica luz de mundo y BVH, respectivamente.
- **Aire.** Doce muestras intercaladas de visibilidad solar, extinción exponencial y una integral aproximada por luz local en el tramo visible. Las cubiertas atenúan la contribución local. Puede quedar grano fino. La integración local no calcula una sombra volumétrica geométrica completa de cada foco.
- **Iluminación indirecta.** Un rebote difuso de corto alcance en dos bandas. Se comprueba la profundidad entre emisor y receptor, se limita la energía preservando el color de los emisores y se atenúa el retorno de superficies mojadas. El resultado depende de la información visible. Los bloques y las sondas del proyecto siguen complementando el pase.
- **Reflejos.** El alfa de sceneLight de 437 guarda cobertura húmeda. Un signo negativo indica que la consulta geométrica ha sustituido al cielo especular. El historial lee el HDR anterior sin posprocesado. Reproyecta el receptor del BVH o la superficie alcanzada en pantalla y descarta discrepancias de profundidad, normal, material y luminancia. Se invalida en cortes, discontinuidad temporal, cambios de luz, recreación de targets y retirada de la capa. Es un filtro de dos cuadros, sin acumulación recursiva.
- **Rayos por software.** El paquete independiente del [visor](SOFTWARE-RT.md) conserva el binding 9. La palabra 5 distingue visor (0) y capa (1). La capa admite hasta 65.536 triángulos opacos de clases 9, 436 y 437, con un material por triángulo, tinte lineal y emisión. Se construye una vez al entrar. Reemplazar o descargar la capa espera la valla y retira tanto pipeline como buffer. Si se rechaza el BVH se registra el error y sigue raster. El modo del visor conserva su propio presupuesto.
- **Presupuesto de mundo.** Un rayo especular para película suficientemente lisa y próxima, hasta 23 m de cámara, 32 m de recorrido y 384 nodos. Solo se acepta el impacto más cercano tras completar el recorrido. El sombreado secundario aproxima cielo, sol y luces puntuales. El BVH excluye personajes, vehículos móviles y materiales transparentes. El suelo conserva el reflejo analítico de lámparas. No hay extensiones de RT, reconstrucción neuronal ni trazado de caminos.

## Comprobación

```powershell
pwsh -File tools/plusd.ps1 -Offline -StructureOnly
pwsh -File tools/plusd.ps1 -Offline -Backend wgpu
pwsh -File tools/validation/window/vulkan_resize_test.ps1 -Project $proyecto
pwsh -File tools/validation/assets/glb_software_rt_test.ps1 -UseExistingBuild -DebugBinary
pwsh -File tools/profiling/plusd-world-light.ps1 -Project $proyecto
```

El perfil requiere el binario debug validado por el lanzador y el proyecto configurado a 1280 × 720. Alterna clásico, raster, software y el orden inverso. Cada ejecución usa entrada fija, validación y 301 cuadros. Descarta el primer bloque de 60, suma sombras, escena y composición con historial de cada bloque restante y registra la media. El mapa local ya está incluido en sombras. Un cambio de resolución, modo incorrecto o fallo de validación invalida la medición. Los recibos y hashes quedan en `No incluye/WorldLight/`. Estos promedios excluyen CPU y presentación y no dan percentiles por cuadro.

## Medición de referencia M02

Sector de andén privado con 22 actores, ocho luces locales y 37.740 triángulos en la capa voxel. Windows, RTX 3060, Vulkan 1.4.341, driver 2559967232, build debug y validación. Medias por ejecución, en ms, correspondientes al protocolo anterior.

| Modo | Ida | Vuelta | Media de ambos |
| --- | ---: | ---: | ---: |
| Clásico | 10,94 | 10,58 | 10,76 |
| Raster mejorado | 11,92 | 11,72 | 11,82 |
| Software | 17,20 | 16,67 | 16,94 |

El BVH ocupó 4.072.316 bytes de datos para 26.327 nodos. Se midieron 18,05 y 18,06 ms antes de calcular una sola vez por rayo las componentes inversas y el tratamiento de ejes paralelos. Hay variación entre corridas también en raster. Se mantiene el modo software opcional por su coste y por superar 16,67 ms de media incluso antes de contar presentación. El perfil no cronometra el arranque, que puede incluir la compilación del pipeline del driver.

La prueba de historial muestreó un píxel cada cuatro filas y columnas desde (0,0). En el cuadro 1 había 0 muestras con peso y en el 24 había 10.815 de 57.600. La lluvia usa reloj de render y no se exige igualdad binaria entre capturas independientes del andén. La regresión GLB con el mismo ejecutable recuperó 1.248 muestras ocultas, seleccionó las 1.248 más cercanas del control azul y mantuvo 1.066 muestras mates.

## Referencias públicas

El objetivo artístico de los emisores de colores se inspira en la [entrevista de CD Projekt RED y NVIDIA sobre Overdrive](https://www.nvidia.com/en-us/geforce/news/cyberpunk-2077-ray-tracing-overdrive-mode-interview/). La [investigación sobre reconstrucción temporal](https://research.nvidia.com/publication/2017-07_spatiotemporal-variance-guided-filtering-real-time-reconstruction-path-traced) ilustra el problema de ruido y estabilidad. PlusD usa un filtro propio más sencillo. [Rockstar muestra GTA VI en PS5](https://www.rockstargames.com/VI/an-extended-look). Esa presentación sirve como referencia visual y no documenta el algoritmo de iluminación global del juego.

## Seleccion explicita de transporte (30 diciembre 2026)

El proyecto acepta graphics.world_lighting = raster (default), selective
(BVH estatico por software en capas elegibles) o classic (control).
CLI: --world-lighting raster|selective|classic. La variable de diagnostico
PLUSD_LIGHTING=software conserva el comportamiento previo; se resuelve
una sola vez en la carga. Las opciones de diagnostico CINE_EMISSION
no forman parte de este selector y requieren activacion aparte.
Si la escena no tiene capa .vxl PBR de alta calidad, selective no instala
BVH. El inspector informa world_lighting_eligible_layers, y el log GPU
confirma la instalacion real. No es trazado de caminos global.
Ver [Plan de madurez hibrida](PLAN-MADUREZ-HIBRIDA.md) para la evidencia.
