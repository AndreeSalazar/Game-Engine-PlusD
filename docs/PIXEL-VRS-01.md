# Escalas-Píxeles GPU 0.1 — VRS regional de composición
01/01/2027. Autor de la idea Eddi Andreé Salazar Matos.
Base e57507c (candidato 7eb058c). Experimental, apagado por defecto.

## Contrato
PLUSD_PIXEL_VRS=1 negocia VK_KHR_fragment_shading_rate attachment
2x2 sample1 y formato R8_UINT COLOR_ATTACHMENT + RATE + TRANSFER_SRC
compatible; sólo QA con entrada fija, 1..361 cuadros y validation/profile.
No mezclar VRS planar (independiente), escala global, path/CINE/RVS live,
caché radiancia, Bloom, alias historial ni vidrio/nieve. La escena y
todas sus guías siguen a resolución nativa. Shader tile-rate toma HDR y
geometría actuales; examina los 256 píxeles de cada tesela 16x16 y halo
de un píxel, exige material mate estático 438, profundidad>=8, normal/
color/coherencia, no bordes parciales. No usa identidad persistente
ni historia obsoleta; un material no equivale a identidad de superficie.
Los tiles aprobados usan rate 5 (2x2), los demás 0 (1x1). 4x4/240 no
se habilita todavía. En el primer cuadro y giros/traslación bruscos,
niebla de suelo, precipitación, night vision, diagnóstico o rayos,
se ejecuta composición nativa. No introducir fallos de calidad a propósito.
Un único rendering instance con rate attachment para base; terminarlo,
barrera COLOR_ATTACHMENT write→read/write, abrir overlay con LOAD y
sin rate; transparente/partículas no heredan la tasa. Layout R8:
UNDEFINED→COLOR_ATTACHMENT→FRAGMENT_SHADING_RATE_ATTACHMENT.
QA de lectura PLUSD_PIXEL_VRS_QA=1 sólo validation, después de idle,
cuenta 0,5 e inválidos en máscara final activa. No hay readback por
cuadro. Timestamps subdividen Compose incluyendo classifier; no
ocultan la preclasificación ni confunden tasa 2x2 con resolución global.
Evidencia de GPU real, aún no game-wide ni supersampling selectivo
con datos de color nativo extra. CPU política y referencia: PIXEL-SCALES-01.

## Pruebas RTX3060
Release SHA 37A8055D1C3B0FBAD52816994A848A699B9F519D8BC9FFBEEAEEE2E61BCB87F3.
Copia de M81 se cambia exclusivamente weather ground_fog→clear;
original intocado. Otra copia L22 clear para recorrido. Hardware negoció
attachment. Se aislaron las creaciones de pipeline planar del piloto
de composición, para mantener fallback de niebla nativo.
6 capturas 120 cuadros 1080p Ultra validation, input fijo:
- Clear2: B 119 cuadros de classifier (primer cuadro nativo), máscara
  final 6974 full, 1186 coarse, 0 desconocidos (14,53% tiles).
  RGB8 A/B 99,6236% dentro de 2, MAE .031276, max24, p99 1.
- Fog: B 0 cuadros classifier; A/B 100% exacto, max0. No usar VRS en
  lluvia/niebla sin validar.
- Motion: B 119 cuadros classifier, 7119 full, 1041 coarse, 0 desconocidos.
  A/B 99,4620% dentro de 2, MAE .040219, max28, p99 2.
  Una captura final de movimiento; no examen temporal de todos los cuadros.
Sin VUID/SYNC-HAZARD/Validation Error observado.
Recorrido L22 clear A/B/B/A, 361 cuadros por pasada; últimas cuatro
ventanas GPU (ms; classifier incluido en compose):
| Caso | GPU total | Compose | Classifier | Base | FPS | p95 | p99 |
|---|---:|---:|---:|---:|---:|---:|---:|
| A1 |12.39210|5.41790|0|5.41757|70.12|16.792|17.397|
| B1 |12.11162|5.18907|.14920|5.03480|71.68|16.468|16.997|
| B2 |12.11415|5.16023|.15035|5.00463|71.64|16.413|16.897|
| A2 |12.39003|5.42130|0|5.41648|70.34|16.835|17.290|
Compose media A 5.41960→B 5.17465 (-4,52%), GPU total media
12.391065→12.112885 (-2,25%); p95 y p99 mejoran en ambos B.
360/361 classifier en cada B. 1444 profile +720 validation y un
ensayo preliminar de otros 120 cuadros sin errores.
106 backend tests, 1 ignorado; Clippy y Release, mantiene módulos <1000.
Decisión: piloto opcional con mejora repetida y guardas verificadas;
no default hasta escenas con efectos distintos y secuencia temporal.
Evidencia privada No incluye/PIXEL-VRS-20270101-123100.
Siguiente: CPU referencia como sugerencia negativa (jamás puede forzar
un tile coarse), capacidad 4x4 comprobada y criterios más estrictos en
regiones tranquilas; mantener native fallback y medir coste de todo.