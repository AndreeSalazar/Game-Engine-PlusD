# Nieves · Paso del Viento

Primer sector frío de Test 3D World. El valle de **512 × 512 m** contiene un camino de servicio de unos 61 m, un refugio de ladera, una torre de comunicaciones, balizas y abetos nevados. El perfil `terrain_surface: "snow"` mezcla nieve y roca según pendiente y relieve. El perfil de atmósfera reduce contraste en el horizonte. Tres decoraciones Megascans locales aportan detalle escaneado junto al sendero.

El sector del refugio ahora forma parte del terreno paginado del atlas en esta misma escena. El relieve autoral se conserva en los primeros 128 m por eje desde el centro y se mezcla gradualmente con el procedural hasta 224 m. La textura del suelo conserva su fase al cambiar de origen.

```powershell
$project = '.\projects\Test 3D World\Labs\Nieves'
& .\tools\plusd.ps1 -Offline -Run -Backend dx12 -Project $project
# Para comparar, cerrar la ventana y repetir con Vulkan.
# & .\tools\plusd.ps1 -Offline -Run -Backend vulkan -Project $project
```

WASD desplaza la cámara, ↑/↓ cambia la altura, clic captura el ratón y Esc lo libera. Para inspeccionar normales y rugosidad, mira el talud de lado y observa el montón desde arriba. Para revisar profundidad atmosférica, compara esos dos planos con las laderas lejanas.

### Cámara profesional

Pulsa **F6** para cambiar entre cámara libre y profesional desde la misma
posición. En cámara profesional, **F7** recorre las lentes de 24, 35, 50 y
85 mm. **F8** y **F9** ajustan la exposición de −2 a +2 EV en pasos de ⅓.
**F10** alterna sombras adaptativas, referencia y estándar. El título
muestra los ajustes activos. Al regresar a cámara libre se
restauran el campo de visión y la exposición de exploración.

La proyección de la lente gobierna tanto el raster como la selección de
geometría. El modo profesional reduce el error permitido de LOD del
terreno. El filtro adaptativo amplía de 3 × 3 a 5 × 5 cuando las muestras
centrales detectan un borde. La referencia usa el filtro 5 × 5 completo
para comparar. Ambos usan los mapas existentes y la salida HDR del renderer.

### Probar el enlace boreal

1. Desde el inicio, avanza hacia el marco cian. Pulsa **E** a menos de 3 m y cerca de la altura del suelo.
2. La cámara aparece a cuatro metros del segundo marco, a aproximadamente 1 km del refugio. Acércate al marco y pulsa **E** para volver.
3. Comprueba que la luz cálida, los edificios y los escaneos pertenecen al refugio al llegar a cada extremo. Camina fuera del sendero para comprobar que el relieve local se une al atlas sin cambiar escenas.

Cada extremo tiene un volumen sensor invisible de **24 m** alrededor del marco, entre 2 m por debajo y 8 m por encima de su altura de suelo. Al entrar, el motor prepara la ventana de llegada en segundo plano y después la de retorno. El atributo `preload_radius_m` de la escena permite ajustar el radio. **E** mantiene su alcance de **3 m** y su propia comprobación de altura. Si el destino sigue en preparación cuando se pulsa, la escena actual permanece activa hasta que esté disponible.

Cada llegada conserva una ventana de 169 páginas. El motor activa sus buffers y recalcula la visibilidad desde la nueva cámara. La bitácora registra el sensor, la preparación, la activación y el envío del primer cuadro.

Los materiales con máscara descartan píxeles sin cobertura antes de evaluar la luz. Las luces puntuales omiten el cálculo de sombras en puntos fuera de alcance o de espaldas a la luz. Las superficies que reciben luz conservan las pruebas contra los bloqueadores locales.

Los marcos dejan ver el terreno inmediato. La vista del destino a través de la abertura, el cruce continuo con cuerpos físicos y la herramienta gravitatoria requieren profundidad de portal, colisión y un contrato de pose y velocidades. El laboratorio independiente [Atlas Boreal](../Atlas%20Boreal/README.md) conserva sus saltos de diagnóstico.

## Visor nativo con ash

Abre `tools\launchers\nieves\NievesVulkan.cmd` desde Windows. Para medir, añade
`-Backend ash` al comando del benchmark de abajo. Esta ruta sigue el mismo
itinerario Refugio ↔ Torre y conserva dos sectores en GPU. Camina con
**WASD**; **clic** captura el ratón, **Esc** lo libera y **F6** alterna la
altura de ojos con una vista alta. **E** conserva el salto de laboratorio.
Sigue el sendero alrededor del refugio y cruza el marco para continuar a la
torre. La ruta nativa tiene bruma, nieve pisada, contacto bajo los objetos,
pinos con viento y crujidos al caminar; no requiere descargar recursos.
Para medir este paseo, usa `tools/validation/nieves-world/nieves-look.ps1`.
El lanzador `tools\launchers\nieves\NievesVulkanFab.cmd` añade los tres escaneos locales si
ya están en `Assets/Imported/Fab/`. Añade `-VertexSnow` o `-VertexProps`
para comparar cada material con su control por vértice en ash.

## Laboratorio por categorías

La ruta de construcción visual de Nieves está en
[docs/NIEVES-LAB.md](../../../../docs/NIEVES-LAB.md). Separa terreno y
materiales, clima, iluminación, vegetación, agua e hielo, estabilidad,
audio, reactividad, streaming y herramientas. Cada carril tiene una prueba
de salida; no se considera hecho sólo por añadir una opción al menú.

Prueba `tools\launchers\nieves\NievesVulkanClima.cmd`: F7 reinicia el frente acelerado de
nieve y deshielo. Los copos son 3D: al girar, siguen en el valle y
desaparecen detrás de objetos. El viento alinea la caída, las copas y el
barrido sobre el sendero. No cambia la geometría, la colisión ni el benchmark de
teletransporte. El relieve dinámico y el guardado se desarrollan aparte.

## Talleres de fractura procedural

Arranca `tools\launchers\nieves\NievesVulkanFractura.cmd`. Acércate al taller a la derecha
del Refugio y pulsa **R** apuntando a una pieza para fracturar, o **P** a
corta distancia de una caja suelta para empujarla sin romperla. **B** lo reconstruye si
no ocupas el muro. **F8** alterna la linterna de la Regla de Ojos.
**E** cruza a la zona de Torre, donde hay otro taller.
Consulta el [contrato y las pruebas](../../../../docs/NIEVES-FRACTURA.md).

## Benchmark automático de dos sectores

Desde la raíz de PlusD, en Windows:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\profiling\plusd-nieves-bench.ps1 -Cycles 21 -GpuMemory
```

Para una verificación rápida: `-Cycles 2`. En una segunda medición usa `-StreamedFirst`
para invertir el orden y reducir el sesgo de la caché del sistema operativo. No redimensiones
ni minimices la ventana. Los informes aparecen en `target/nieves-bench/<fecha>/`. Conserva el
JSONL de cada modo y sus resúmenes. En equipos sin NVIDIA se puede omitir `-GpuMemory`.

- **Qué hace y por qué:** alterna entre Refugio y Torre (~1 km) en un corte exclusivo del
  benchmark. Traslada parte del contenido original a Torre y agrega 32 instancias de abeto
  por sector usando la ruta actual por modelo. Los modelos GLB del refugio y la torre son
  conjuntos distintos. No se modifican la escena normal, el portal E ni Atlas Boreal.
- **Qué consume:** el nivel versionado de Nieves, la misma ventana de terreno de 169 páginas
  y el mismo recorrido en ambos modos. Los dos marcos y los mapas de nieve y roca son
  comunes y se cargan al iniciar. `resident` prepara los modelos de ambos sectores al inicio.
  `streamed` abre y decodifica cada GLB al entrar por primera vez al sector, y sube sus
  recursos antes del primer cuadro del destino. La carga de modelos de esta prueba es
  síncrona a propósito: mide el costo base, no es un streamer asíncrono de producción.
  Los sectores ya visitados se conservan en GPU (máximo dos); el terreno sigue su propio
  camino y puede volver a construirse. No se fuerza el vaciado de la caché de Windows:
  “primera visita” no equivale a “SSD frío”.
- **Qué entrega:** `nieves_jump` separa construcción de malla, preparación de buffers,
  lectura + decodificación de GLB, creación/subida de modelos por CPU, activación
  (incluye los modelos) y solicitud → primer cuadro **enviado** a presentación.
  No es tiempo de escaneo en pantalla ni una medida aislada de GPU/SSD. `nieves_summary`
  reporta primera visita, mediana/p95 de repeticiones y p95/p99 de intervalos entre cuadros
  tanto durante el salto como en los 20 cuadros siguientes a cada llegada. El primer salto
  sale de un punto intermedio; los restantes cruzan de extremo a extremo.
  El script registra el pico observado del working set del proceso y, con `nvidia-smi`,
  el uso total del adaptador (incluye escritorio/otras apps; muestreo cada 200 ms).
- **Dueños:** `src/benchmarks/nieves_bench.rs` define ruta y métricas, `src/explore.rs` integra
  activación/presentación, y `tools/profiling/plusd-nieves-bench.ps1` ejecuta el par y guarda informes.
- **Salida del carril:** cada modo debe emitir 42 saltos con 21 ciclos, dos primeras visitas
  y dos resúmenes de 20 regresos. Resident no debe subir modelos en los saltos; streamed los
  sube sólo en las dos primeras llegadas. Confirmar a ojo que refugio y torre aparecen en
  sus respectivas llegadas; el marcador de software no certifica qué quedó dentro del encuadre.

[Plan para llevar Nieves a Vulkan nativo](../../../../docs/NIEVES-VULKAN.md).

## Lista de calidad del mapa

| Elemento | Qué aplica este corte | Qué mirar al abrirlo |
| --- | --- | --- |
| Sendero | Grava y nieve compactada mezcladas en la superficie del terreno, rodadas, hombros suaves y dos ramales. | Acceso al refugio a la izquierda y desvío a la torre a la derecha. |
| Refugio | Zócalo y escalón biselados, fachada con juntas, cubierta inclinada, nieve de tejado, marcos, tirador y luminaria. | Luz cálida junto a la entrada y sombra anclada alrededor del zócalo. |
| Torre | Pórtico de acero, diagonales, anclajes con pernos, concreto mate, caseta técnica y baliza superior. | Viga, cielo y roca conservan formas distintas en la silueta. |
| Paisaje | Tres siluetas de abeto con ramas irregulares, dos ventisqueros, roca en pendientes y niebla fría. | El camino, árboles cercanos y cordillera se leen a distintas profundidades. |
| Nieve | Color sRGB, normal lineal y AO/Rugosidad en R/G con repetición cada 3 m. | La luz rasante revela relieve. El brillo permanece ancho y la textura pierde detalle con distancia. |
| Roca | Color sRGB y normal lineal con repetición cada 4 m. Rugosidad de roca fija. | Cambian el color y el relieve en los bordes donde disminuye la cobertura. |
| Variación macro | Campo procedural que modula color y cobertura. El detalle fino se atenúa entre 14 y 76 m. | Moverse a lo largo del sendero y buscar juntas repetidas y parpadeo. |
| Sombras | Mapa direccional de 4096², filtro más amplio en el perfil invernal y contactos locales. | Bajo luz rasante revisar escaleras, postes y apoyo sobre la nieve. |
| Iluminación | PBR del terreno, luz ambiental enfriada, sol atenuado y luminaria cálida con bloqueador. | Ver el suelo cerca de la puerta y comparar con el lado opuesto del refugio. |
| Portabilidad | Texturas y props originales versionados. GLB de Fab y sus anclajes se instalan localmente. | La escena carga con o sin el manifiesto local. |

### Composición y diagnóstico

1. Desde el inicio, seguir las balizas hacia el refugio y volver al cruce. Revisar que el acceso coincida con el escalón y que el sendero conecte al zócalo de la torre.
2. Acercarse a un borde nieve/roca y bajar la cámara. Una muesca muy pequeña debe aparecer con luz rasante y desvanecerse por mip. La pendiente del terreno sigue siendo la que da forma a la silueta.
3. Subir sobre el sendero y observar el contraste del refugio con la cordillera. Comparar relevos y sombras en DX12 y Vulkan, con el mismo tamaño de ventana.
4. Para un A/B, copiar el manifiesto de escena local, retirar `snow_textures` y `snow_trail` y volver a abrirlo con la misma cámara. Ese caso conserva el color procedural. Para aislar el camino, retirar solo `snow_trail`.
5. Para medir, separar bytes lógicos de mapas, memoria de proceso y memoria total del adaptador. Registrar resolución y recorrido. Un fotograma fijo sirve para una primera muestra de residencia. El recorrido exige p95/p99 y tiempos por pase.

Los cinco mapas de 512² tienen su cadena de mips completa y suman **6,67 MiB** de texels RGBA8. La profundidad de sombra de 4096² equivale a **64 MiB** lógicos en Depth32Float. Son cifras de recursos concretos. La memoria total incluye GLB, buffers, targets, alineación y recursos de otros procesos. La escena pide 1600 × 900 en el arranque.

Las texturas originales se regeneran con `node tools/content/make-winter-textures.mjs` en Node 24. Los props originales se regeneran con Blender y `Construcción para blender/Python/Entornos/make-winter-station.py`. Los mapas generados son procedurales. Los dos objetos de Fab aportan el detalle fotográfico escaneado.

### Evidencia del arranque anterior (N02)

| Prueba | Resultado |
| --- | --- |
| Formato, Clippy y pruebas del workspace | Pasaron con `tools/plusd.ps1 -Offline`. |
| Nieves con Megascans · DX12 y Vulkan | Presentación a 1600 × 900 en RTX 3060, 16 decoraciones y cuatro huellas de oclusión de contacto. |
| Copia con archivos versionables · DX12 | Presentación a 1600 × 900 en la misma GPU, con 14 decoraciones. |
| Terreno calido · DX12 | Presentación a 1280 × 720 con el perfil anterior. |
| GPU total · DX12 al inicio | `nvidia-smi` informó 2817–2822 MiB de 12288 MiB durante tres muestras con escena abierta. |
| GPU total · Vulkan al inicio | `nvidia-smi` informó 2937–2942 MiB de 12288 MiB durante tres muestras con escena abierta. |

La lectura de `nvidia-smi` incluye el escritorio y demás aplicaciones. Las muestras corresponden a la cámara inicial. El recorrido manual y sus tiempos p95/p99 quedan pendientes.

### Verificación del tramo del refugio (N03)

- La RTX 3060 presentó Nieves a 1600 × 900 en DX12 y Vulkan. Cargó 22 decoraciones con los dos escaneos locales y el mismo volumen lógico de mips de suelo.
- Terreno calido presentó en DX12 a 1280 × 720. Formato, Clippy y pruebas del workspace pasaron.
- La inspección del recorrido a altura humana queda pendiente. Usar los tres encuadres de la sección de diagnóstico.

## Contenido Fab y Unreal Engine

De la biblioteca local se usan los escaneos de nieve de la tabla. [Automotive Winter Scene](https://www.fab.com/listings/33a02039-7689-457e-b589-d8a6d719cbeb) sirve de referencia para rodadas, hombros y acumulación junto a la vía. Su ficha ofrece un proyecto Unreal. Se eligieron abetos propios para contar con tres variantes inmediatamente y conservar una escena reproducible. [Snow Covered Spruce Tree](https://www.fab.com/listings/01f75103-fefe-4592-9efb-321157f87fa8) es un candidato GLB para comparar una conífera de primer plano cuando se verifique el acceso.

| Ruta | Aplicación a PlusD |
| --- | --- |
| **Fab entrega GLB** | Descargar calidad media primero. Validar malla, escala, UV0 y mapas embebidos. Los dos primeros escaneos son [Snow Embankment](https://www.fab.com/listings/3d107ff1-74c8-47ae-82b5-c5e9e2146beb) y [Snow Pile](https://www.fab.com/listings/8e55612b-1f02-4262-aad4-f1a00dfa7c62). |
| **Fab entrega FBX, OBJ o texturas** | Importar en Blender, ajustar origen y escala en metros, reconstruir material metallic-roughness y exportar GLB. Validar normales lineales, color sRGB y rugosidad/metalicidad empaquetadas. |
| **Fab entrega un paquete para UE** | Para piezas estáticas cuya licencia permita el uso en PlusD, usar el exportador glTF de Unreal y preparar el GLB resultante. Materiales procedurales requieren horneado o reconstrucción. |
| **Blueprints, Niagara y paisajes de UE** | Recrear comportamiento y efectos en PlusD. Los recursos exportables de un paquete pueden aportar mallas, texturas y animaciones según el caso. |

La disponibilidad y la licencia se comprueban por adquisición. Fab Standard permite herramientas compatibles. Las adquisiciones antiguas de Quixel y los paquetes restringidos a Unreal siguen los términos que les correspondan. [Licencia de Fab](https://www.fab.com/eula?lang=en) · [Adquisiciones de Megascans](https://dev.epicgames.com/documentation/en-us/fab/purchasing-and-downloading-assets-in-fab) · [Formatos de Fab](https://dev.epicgames.com/documentation/fab/exporting-assets-from-fab-in-launcher) · [Exportador glTF de Unreal](https://dev.epicgames.com/documentation/en-us/unreal-engine/how-the-gltf-exporter-handles-unreal-engine-content)

Los originales se conservan en `Assets/Source/Fab/`, las copias preparadas en `Assets/Imported/Fab/` y los anclajes locales en `ProjectSettings/LocalModels.json`. El nivel base abre desde Git. Para preparar un GLB estático descargado, ejecutar desde la raíz con Blender instalado.

```powershell
& $blender --background --factory-startup --python-exit-code 1 --python 'Construcción para blender/Python/Entornos/prepare-static-glb.py' -- $source $destination --pbr
```

Para reproducir la colocación local, usar estas entradas en la lista `decorations`. Cada `model` incluye `Assets/Imported/Fab/` desde la raíz del proyecto. Los anclajes opcionales de contacto oscurecen el apoyo.

| Copia preparada | Posición XZ | Preparación |
| --- | --- | --- |
| `SnowEmbankment.glb` | `[8.4, -6.8]` | `--pbr` |
| `SnowPile.glb` | `[7.8, 2.2]` | `--pbr` |
| `RockySnowPile.glb` | `[-8.3, 13.3]` | `--pbr --sink 0.18` para integrar el borde abierto. [Rocky Snow Pile de Quixel](https://www.fab.com/listings/59841190-6e9e-449b-bb9e-61c9bcd85269) |

### Próximos recursos de primer plano

La revisión del refugio incorpora tablas con tres tonos, nieve del tejado modelada con bordes y espesores variables y ventanas con carpintería saliente y una emisión más tenue. Dos afloramientos propios cubren el plano intermedio y un abeto con ramillas adicionales queda cerca de la entrada. El [Atlas Boreal](../Atlas%20Boreal/README.md) usa terreno procedural y se abre como proyecto independiente.

- **Abeto principal.** Probar una conífera GLB con ramas y recortes vistos de cerca. La ficha de Snow Covered Spruce Tree declara unos 40.000 triángulos y texturas 2K. Reservarlo para el primer plano si su silueta mejora la toma. Su adquisición todavía no se ha confirmado. [Snow Covered Spruce Tree](https://www.fab.com/listings/01f75103-fefe-4592-9efb-321157f87fa8)
- **Refugio.** Probar nieve de techo con espesor irregular y madera envejecida con orientación real de tablas. Para la cubierta y las uniones de la torre, evaluar chapa escaneada y calibrar la rugosidad bajo luz rasante. [Rusty Metal Sheet de Quixel](https://www.fab.com/listings/6e61dcd3-eccc-46f9-970c-23f69868db38)
- **Laderas.** Introducir afloramientos verticales en el relieve intermedio. Ice Cliff es más apropiado para una pared con hielo que para la nieve del camino. [Ice Cliff de Quixel](https://www.fab.com/listings/198d6561-73ca-4d4e-adc5-efe457f5c793)
- **Luz y vidrio.** Darles profundidad a las ventanas con marcos interiores, una luz visible dentro y un reflejo del cielo distinto de la emisión. Comparar exposición fija antes de añadir niebla volumétrica o reflejos más caros.

La carpeta `No incluye/Documentos de Graficos` conserva la procedencia local y los candidatos de la biblioteca.

## Siguiente prueba a escala

Extender el valle conectando páginas deterministas de 32 m al streamer. El primer recorrido de **1 km** debe mantener el suelo disponible, conservar la nieve alineada en bordes y acotar memoria, tiempos de subida y p95. En el renderer, los futuros sectores deben suministrar un origen estable para la variación de superficie al cambiar de origen de cámara. Sombras de contacto, partículas de ventisca, huellas y acumulación dinámica requieren pruebas visuales y presupuestos propios. Una vez medido ese primer corredor, el [plan regional](../../../Primer%20Juegos%20de%20Prueba%20Shooter/README.md#escala-y-recorrido) define los saltos a distrito y región.

| Pendiente | Criterio de salida |
| --- | --- |
| Fotometría y referencias | Elegir tomas cerca, media distancia y gran plano. Mejorar color y relieve comparando con nieve y roca escaneadas, luz frontal y rasante. |
| Sondas locales | Una muestra de roca húmeda y metal bajo la misma luz. Comparar el reflejo desenfocado con la rugosidad y su orientación. |
| Clima coordinado | Dos estados, despejado y cubierto, controlan exposición, ambiente y niebla. Medir estabilidad y tiempos antes de simular volumen. |
| Ventisca y marcas | Nieve en movimiento con límite de densidad. Decals de huellas bajo presupuesto y con persistencia de sector. |
| Movimiento y colisión | Controlador de suelo, colisionadores de edificios y prueba de acceso. El recorrido actual usa cámara libre. |
| Streaming y formatos | Medir reutilización de mallas y texturas, aplicar mips residentes según distancia y evaluar formatos de GPU, incluido KTX2 como contenedor. |
| Calidad temporal | Probar aliasing, sombras y silueta al girar y atravesar sectores. Preparar profundidad y movimiento antes de añadir reconstrucción temporal. |
| Mapa regional | Abrir el corredor de 1 km en frío y caliente. Repetir ruta con memoria acotada antes de ampliar a distritos. |
