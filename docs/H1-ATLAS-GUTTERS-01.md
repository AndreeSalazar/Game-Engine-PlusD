# H1: atlas de materiales, mipmaps y luz estatica (01)

## Contrato comprobado

- Material 437, RGBA8, seis mipmaps 2048/1024/512/256/128/64.
- Cada nivel tiene 4 tiles con interior de 960/480/240/120/60/30 y gutter de 32/16/8/4/2/1 texeles. No se modifica el UV ni el sampler Vulkan.
- El slot 0 es periodico; 1, 2 y 3 conservan el borde (segun la receta de exportacion existente). Promediar el atlas entero conserva el gutter periodico, pero no el borde clamped: la ultima muestra del interior tiene otro footprint que el gutter promediado. El mip debe repadearse DESPUES de reducir su interior; no se mezclan slots.
- `world_atlas_gutters.py`: CLI offline, genera un nuevo archivo solo con `--output`, no sobreescribe, valida longitud exacta, conserva interiores bit a bit, incluyendo normal, AO, roughness y metal, y es idempotente. No carga esta operacion a la GPU ni altera archivos fuente.
- Autotest: 24 combinaciones tile/mip, gutters contaminados artificialmente, interiores exactos, idempotencia, tres longitudes invalidas rechazadas.

## Evidencia de atlas autorado

Dos archivos originales de VOID WORLD (22,364,160 bytes cada uno). En los seis mips, los contenidos de los interiores se conservan exactamente. El defecto medido era de hasta 165 niveles RGB8 en los gutters de color y 102 en superficie; 70,231 y 71,746 texeles de gutter rectificados. Slot 0 y mip 0 intactos, sin modificar tamaño. Auditoria de la cadena de promediado anterior: 1 unidad maxima por redondeo en los cinco niveles derivados, incluyendo color SRGB promediado en lineal. No se toca el filtrado de color ni la rugosidad.

Banco Vulkan con los atlas autorados, 12 paneles ASH2, escala UV .5/4/12 y UV espejada en la fila intermedia. Misma compilacion Release (`17F82476...`), 1920x1080, A/B/B/A, 24 frames cada uno, 96 frames y cuatro capturas. Sin VUID/SYNC. Controles A/A y B/B maximo 1 RGB8, slot 0 exactamente igual en ROI; A/B 4,226 pixeles con diferencia >2, coincidencia exacta del conteo en la repeticion, maximo 44. Este es un test de consumo del atlas y calidad del gutter, no una ganancia de FPS ni una certificacion de toda la escena. Los originales y Runtime no se modifican; los candidatos son privados.

Reproduccion: `python tools/validation/world_atlas_gutters.py --self-test`; `python tools/validation/world_atlas_gutters.py <atlas.rgba> --output <nuevo.rgba>`; `python tools/validation/world_atlas_gutters_qa.py <Assets> <plusd-vulkan.exe> <carpeta-nueva>` (ventanas Vulkan visibles). Evidencia local H1-ATLAS-GUTTERS-20270101-172300.

## Separacion de iluminacion estatica y dinamica

PlusD ya deriva sondas de irradiancia en CPU al cargar capas estaticas (coast/probe_bake.rs): hasta 16 sondas por escena, con candidatos por celdas de 4 m, y listas conservadoras de oclusores y candidatos en el shader. AO del atlas es otro dato precalculado, no luz emitida. La GPU sigue evaluando visibilidad, respuesta material y mezcla; no es un lightmap completo. Un objeto inmovil no implica que su iluminacion sea constante.

Siguiente contrato H1: lightmap de irradiancia difusa estatica por sector, independiente de AO y del atlas PBR repetible, con UV2 no solapadas, espacio lineal y version por geometria/luz/horneado. Emision decorativa estatica puede hornearse para rebote, pero no sumar dos veces su luz directa. Sol, clima, sombras de Rei/titanes, reflejos especulares, fuentes interactivas y objetos movibles conservan el camino dinamico; variar el dia/noche necesita bases separadas o un fallback dinamico. En invalidacion de sector o falta de UV2, conservar sondas/raster existentes. Medir equivalencia visual y coste CPU/GPU/VRAM antes de habilitar el lightmap; no declarar la GPU exenta de trabajo ni duplicar datos de Loader. No se ha implementado lightmap nuevo en este piloto.
