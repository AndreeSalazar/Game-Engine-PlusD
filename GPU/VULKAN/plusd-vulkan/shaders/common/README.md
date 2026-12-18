# common · contrato compartido

`common/` se reserva para código GLSL consumido por más de una categoría y con
un contrato de pipeline compatible. Todavía no contiene headers ejecutables;
este README describe el criterio, no layouts futuros como si ya estuvieran
implementados.

La iluminación de escena actual pertenece a `scene/sondas.glsl` y se compila en
`scene/terrain.frag`. Su bloque `SceneProbeData` usa el set 0, binding 7:

| Campo | Tamaño | Uso |
| --- | ---: | --- |
| `previousPose[3]` | 48 B | pose anterior del actor |
| `header` | 16 B | cantidad de sondas, bloqueadores y luces locales |
| `probes[16]` | 768 B | posición/radio, dirección/fuerza y color lineal |
| `blockers[16]` | 512 B | cajas AABB de visibilidad de sondas |
| `pointLights[8]` | 256 B | posición/radio y RGB lineal/lúmenes |
| `winterOrigins` | 16 B | origen XZ de las dos rejillas de contacto |
| `winterContacts[256]` | 4096 B | 128 sellos de contacto y deriva |
| `winterCells[256]` | 4096 B | hasta ocho índices de sello por celda, empaquetados en bytes |
| `winterWeather` | 16 B | intensidad de nevada, mm de nieve fresca, humedad y segundos |
| `winterFootBounds` | 16 B | límites XZ de las huellas activas |
| `winterFeet[32]` | 512 B | hasta 16 huellas temporales de Nieves |
| `winterContactLook` | 16 B | X: contacto y acumulación visual; Y: deformación geométrica de la cubierta; Z: perfil de suela; W: recorrido del viento en metros |
| `winterFootFill[4]` | 64 B | 16 alturas de relleno, en metros, una por huella |
| `fracturePoses[64]` | 1024 B | traslación XYZ; W: 0 oculto, 1 intacto, 2 taller desconchado, 3 GLB abierto y 4 GLB desconchado |
| `fractureRolls[64]` | 1024 B | tras la linterna: pivote XY, seno y coseno del giro sobre Z |
| `fractureRigid[128]` | 2048 B | pares de pivote XYZ/validez y cuaternión XYZW para el carril 3D |

Los laboratorios de vigas y sólidos usan etiquetas de material 296–359 para identificar nodos. En ese carril, X/W de `fractureRolls[64]` guardan el valor normalizado del mapa de tensión y su bandera. Las aristas de la sección sólida comparten las mismas poses, pero no reciben el mapa térmico. No se añaden bytes al bloque.
| `eyeTorch` | 16 B | dirección e intensidad de linterna del taller |
| `winterClouds` | 16 B | fase de semilla, cobertura, deriva inferior y deriva alta |
| `winterSkyCamera[4]` | 64 B | ojo y base mundial para el cielo en composición |
| `winterGroundParams`, `winterGroundBox`, `winterGroundHeight[73]` | 1200 B | fuerza, límites y alturas de la rejilla de nieve arrastrada |
| **Total** | **15 824 B** | bloque `std140`, vectores de 16 B |

La cámara y el ciclo de luz viajan en push constants del shader de escena. El
binding 0 conserva la paleta de vértices; los bindings 1–4 son mapas de suelo y
muelle (o nieve y roca en Nieves). Las luces puntuales se comparten entre
Costa y Nieves; sólo el perfil pulido de Nieves consulta contactos y huellas.

Al promover código aquí, registra quién lo consume, su layout Vulkan, tamaño,
etapas y alineación. No declares descriptores de `scene`, `water` o `shadow`
como disponibles hasta que cada pipeline los cree y actualice.
