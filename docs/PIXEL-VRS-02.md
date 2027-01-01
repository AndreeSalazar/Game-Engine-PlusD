# Escalas-Pixeles 0.2: CPU 4K como filtro de VRS 4x4
01/01/2027. Piloto de laboratorio no promovido. Base MASTER 34abd6f.

CPU referencia 4K propone 2452/8160 tiles, 1208 de ellos 4x4. Se carga una
vez un mapa de 8160 bytes convertido a RGBA8 (32640 bytes). CPU no fuerza
ninguna tasa; el shader verifica guia corriente nativa y halo 18x18. Tasa
4x4 solo si capacidad sample1, hint 2, profundidad >=20 m y contraste,
normal y profundidad mas exigentes. 4x4 equivale a 270p de frecuencia de
sombreado sobre 1080p: NO framebuffer 240p, ni supersampling selectivo.
El selector de vertice debe ser external.vert para PixelRateClassifier
(tres vistas). Compose.vert exige binding 12 y por tanto es invalido
para este descriptor; detectado por Vulkan, corregido y reexaminado.

Release SHA 53E3DFFD4CDBE63E6022C85563ECC9E766A43A47DBA24CEB8D2059E8FA5C3498.
Nueve capturas 120 frames en Ultra 1080p, sin VUID/SYNC-HAZARD/error.
- B 2x2 sin hint: 1188 tiles. C2 con hint: 339. D4: 74 2x2 + 264 4x4,
  7822 nativos, 0 desconocidos, 119 cuadros clasificados.
- Motion D4: 162 2x2 + 71 4x4, 7927 nativos, 0 desconocidos.
- Fog: 0 cuadros clasificados. Captura no identica (99.10716% dentro de
  2 RGB8, max139); la carga asincrona/estado entre ejecuciones no se
  ha aislado y no se certifica igualdad. Fallback real ejecutado.
- Hint invalido: ignorado y 1188 2x2, 0 4x4, sin error.
- Clear A/D4 99.70708% dentro de 2 (max246, p99 1); motion A/D4 99.84018%
  (max148). No certificar equivalencia por alto porcentaje, diferencias
  extremas requieren controles de streaming determinista.

Perfil 361 cuadros por caso (ultimas 4 ventanas; GPU total ms incluye
prepare/sun/spot/planar/scene/compose/history; FPS wall, p95 caliente):
| caso | GPU | Compose | Classifier | FPS | p95 |
|---|---:|---:|---:|---:|---:|
| A1 |12.60805|5.53578|0|69.03|16.438|
| B1 |12.27613|5.21863|.15197|70.44|16.117|
| D1 |12.67805|5.62608|.13443|68.91|16.486|
| D2 |12.66410|5.60010|.13475|69.02|16.543|
| B2 |12.27765|5.20167|.15392|70.98|15.994|
| A2 |12.70360|5.56478|0|68.98|16.509|

Decision: no promover. 2x2 sin filtro gana (70.71 FPS; GPU 12.27689 ms).
4x4 con veto global pierde (68.965 FPS; GPU 12.671075 ms). El siguiente
piloto mantiene el 2x2 ya aprobado por guia actual y usa el hint solo
como autorizacion adicional para 4x4. Evaluar costo neto e imagen.
Evidencia privada No incluye/PIXEL-VRS-20270101-123100 (Fix*).

## Variante aditiva 0.2b (mismo laboratorio, tampoco promovida)
Se elimina el veto CPU de 2x2; el hint solo se consulta al considerar
4x4. Todo 2x2 se sigue decidiendo por la guia GPU actual. Release SHA
DD83A6F8AACC332B8D0EDE5038099393B7260631A45DF1430876EB253AA2A80C.
Con cold pipeline: D4 6989 nativos, 903 2x2, 268 4x4; B2 1188 2x2.
Fog D4: cero cuadros clasificados. Recorrido 241 cuadros: D4 7109
nativos, 984 2x2 y 67 4x4; B2 1053 2x2; 240/241 clasificados.
Total 9 capturas 120 + 4 capturas 241, sin errores VUID/SYNC.
Controles A/A no identicos: clear 98.45611% dentro de 2, max238;
fog 97.11863%, max253. Fog A2/D4 96.79162%, max253, classifier 0;
la escena nativa presenta deriva entre ejecuciones aun con cold pipeline.
No atribuir toda diferencia al VRS ni alegar equivalencia exacta.
Recorrido 241 A1/A2 99.96769% dentro de 2, max105; A1/B2 98.37105%,
max169; A1/D4 99.36019%, max104. A1/D4 MAE .052313, p99 2.

| caso | GPU ms | Compose ms | Classifier ms | FPS wall | p95 caliente |
|---|---:|---:|---:|---:|---:|
| A1 |12.57033|5.51625|0|69.57|16.525|
| B1 |12.19002|5.17318|.15175|71.49|16.036|
| D1 |12.30702|5.22215|.16440|71.04|16.121|
| D2 |12.31465|5.23653|.16430|71.03|16.111|
| B2 |12.37513|5.24790|.15308|70.53|16.326|
| A2 |12.74648|5.61313|0|69.04|16.605|

Media GPU A 12.658405, B 12.282575, D 12.310835. 4x4 aditivo
recupera cobertura y estabilidad frente al veto anterior pero no mejora
netamente 2x2 (71.035 vs 71.01 FPS; GPU +.02826 ms). No reemplazar
MASTER 34abd6f ni activar en juego. Próxima estrategia: medir y aislar
reconstrucción de contornos reales a partir de muestras subpixel GPU,
referencias 4K/8K offline como control/selección CPU, sin leer VRAM por
cuadro. 900p Ultra queda como referencia y escalar regiones no equivale
a supersampling. Evaluar A/A antes de A/B, resolución nativa, máscaras de
contorno/UI/transparencia y p95/p99; guardar fallback nativo.
