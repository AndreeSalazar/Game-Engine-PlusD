# H1 PBR: reflectancia metálica bajo luces locales

01/01/2027. Candidato aislado, no instalado. Corrección de una línea en
world-atlas.glsl. El material 437 ya calculaba f0=mix(.04,albedo,metal)
para luz direccional y entorno, pero localDirect usaba
sampleLocalLightsWithSpec que fijaba f0 a .04. Se reutiliza
sampleLocalLightsWithF0 existente y el mismo f0 del material.
No se altera diffuse, rugosidad, sombras, atlas, UV, luz ni RT.

RTX3060, carta sintética 1920×1080, 4 slots cobre dieléctrico/metálico,
oro dieléctrico/metálico; mismo roughness y fuente blanca por panel.
12 ejecuciones ×24 cuadros, día/noche, luz encendida/apagada, local-direct
y final. Vulkan Validation sin VUID/SYNC. SHA A
E69B1A05867F7BC0D5B6DF7A2B8A238099D3C5B8D26517A048B92DAF4535DD8E;
SHA B FE0B786D6CD4F42C29BA8ED7E17548A20416E15DC103DFBCC51CE32FEEE33757.

| local-direct noche, ROI de 7200 píxeles | A RGB8 medio | B RGB8 medio | max diferencia |
|---|---|---|---:|
| cobre dieléctrico | 213.40,150.90,101.58 | idéntico |0|
| cobre metal |107.50,107.50,107.50|237.39,185.32,113.15|143|
| oro dieléctrico|227.63,210.29,124.28|idéntico|0|
| oro metal|65.28,65.28,65.28|200.94,180.88,64.93|152|

Diurno local-direct mismos resultados; color final día/noche mantiene
dieléctricos exactos y devuelve cromaticidad a metales. NightOff
local-direct pantalla entera exacta, final max1. Los assertions de
tools/validation/pbr_local_f0_qa.py verifican 4 controles metálicos
y dieléctricos y ausencia de efecto sin luz. Son valores RGB8 del
diagnóstico, no reflectancia lineal medida ni certificación BRDF total.
No se presenta como mejora de FPS.

Control regresivo MERIDIAN QA-Clear-Corridor 1080p Ultra, 125 capas:
**ninguna 437** (81 material 436 y 44 material 438). No es una validación
del material corregido en esa ciudad. A/A presenta deriva fuerte:
90.82943% dentro de 2, MAE1.3024, p99 22, vs A1/B1 93.25984% y
A2/B1 90.29032%. No atribuir diferencias al F0. Capturas A1/B1/A2 sin
VUID/SYNC. Perfil 361 cuadros A/B/B/A:
| modo | GPU ms | escena ms | compose ms | p95 wall | p99 wall | FPS caliente |
|---|---:|---:|---:|---:|---:|---:|
|A1|12.65695|4.987425|5.561575|16.702|17.274|69.73|
|B1|13.081525|5.10605|5.7119|17.016|17.861|67.87|
|B2|13.0693|5.031225|5.753325|16.698|17.647|67.79|
|A2|12.93925|5.039275|5.688275|16.945|18.983|68.18|

Media GPU 12.7981→13.0754, control también varía; no demostrar ausencia
de regresión. Promoción pendiente de carta y escena 437 autorada estable,
control A/A, perfil separado y revisión artística. H1 no se declara verde.
107 pruebas backend +1 ignorada, Clippy, Release; evidencia
No incluye/H1-LOCAL-F0-20270101-165200, Charts/result.json.
No modificar ni instalar el juego. Siguiente: copiar fixture de 437
autorizada (Sector/Clasico) con cámara fija, controlar animación y coste;
check RT selectivo cuando BVH real presente.

## Escenario autorado 437: 01/01 17:08 Lima

Copia independiente del Sector original de VOID WORLD, hashes de siete
entradas preservados. Su atlas tiene metalicidad cero en los cuatro
slots (la calle original no puede mostrar un metal espectral por sí
sola). Variante de laboratorio etiqueta dos colores autorados como
tiles 1/2 y cambia únicamente su canal metal en las seis mips,
sin editar los archivos del juego. Primer banco conserva lluvia y
actor; control temporal tiene deriva. Segundo banco de calibración
retira actor y precipitación, cámara y reloj fijos, conserva geometría,
atlas y luces autoradas. 16×24 cuadros por banco, 768 cuadros total,
Vulkan sin VUID/SYNC. Misma identidad de Release A/B anterior.

| caso calibrado | A/A y B/B | A→B |
|---|---|---|
| Original-direct | RGB exacto | RGB exacto, 2073600 píxeles |
| Original-final | máximo 1 RGB8 | máximo 1 RGB8 |
| MetalVariant-direct | RGB exacto | 79093 píxeles >2, recuento repetido exacto |
| MetalVariant-final | máximo 1 RGB8 | 72311 píxeles >2, recuento repetido |

Bajo lluvia original 5/2073600 píxeles >2 en un par direct, cero en
el otro; final presenta deriva, no afirmar igualdad en lluvia. Variante
directo bajo lluvia cambia 91274/131477 píxeles >2 frente a 28042/23580
en controles, evidencia indicativa. Es el banco calibrado el que
certifica el cambio deliberado del material.
Prueba automática exige preservar Original y repetición de MetalVariant.
Fuentes originales verificadas tras el examen.

Perfil 361 cuadros, ventana caliente 240, sin captura/validation:
| caso | A GPU ms | B GPU ms | A p95 wall | B p95 wall |
|---|---|---|---|---|
| Original A/B/B/A |14.1230,13.7120|17.3497,13.5584|18.848,19.765|19.245,18.374|
| Original repetición B/A/A/B |13.9888,13.9737|13.9253,13.8602|19.310,19.242|19.222,19.169|
| MetalVariant A/B/B/A |13.9162,13.8666|13.6578,13.9879|19.553,19.227|18.611,19.124|

La primera B1 fue lenta; no se reprodujo al invertir el orden.
No afirmar mejora de rendimiento. No se detectó regresión repetible
en el perfil calibrado; 60 Hz estricto no aprobado. La corrección
conserva el material original y la respuesta de metal bajo luces
locales se verifica en geometría auténtica etiquetada en copia.
Apta como corrección delimitada de H1, no madurez PBR global.
Evidencia Real437 y Real437-Calibrated en carpeta anterior.


**Promoción delimitada:** se incorpora únicamente la corrección de F0
y los dos harness a MASTER tras certificar material original y variante.
No se integra el banco H2 ni cambia el Runtime instalado; los binarios
medidos fueron los checkpoints aislados especificados arriba.
