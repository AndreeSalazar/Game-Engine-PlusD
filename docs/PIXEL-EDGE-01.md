# Pixel Edge 0.1: reconstrucción de cobertura con muestras existentes
01/01/2027. Laboratorio, no promovido. Base 03bc2c9.
Carril: consume color 900p y guía normal/depth del cuadro actual; entrega
salida 1080p. Dueños spatial-upscale.frag y present/spatial_scale.rs.
PLUSD_RVS_EDGE_AA=1 solo con escala QA ya acotada; no RT, niebla,
precipitación, night/diagnóstico. Dos pares coherentes por orientación,
colores por superficie coherentes, discontinuidad a ambos lados. Mezcla
acotada a colores ya existentes, no genera muestras subpixel reales.
Ambigüedad, esquinas y texturas dentro de la guía conservan método base.
No es un filtro de sharpening ni supersampling real ni calidad nativa.

Oráculo analítico Python 384x216, 320x180 centros, 8 fases de subpixel,
referencia 64 muestras/píxel. 663552 píxeles revisados. MAE global
.00313291→.00271368; contorno verdadero 16355 píxeles .11835016→.09216369
(-22.13%); alambres/cartel .10743566→.08838463 (-17.73%); error temporal
de diferencia .00151408→.00144865. No medir FPS con oráculo CPU.

GPU RTX3060 Ultra 1080p, Release SHA
814CD7B37666FA084E7E4D3FF42A85B6787302A36855BC0E165000AF5702FCFB.
21 capturas validation: escena original y copia 30 capas (sin streaming),
4K nativo dos veces por escena como referencia reducida en luz lineal,
900p base y candidato, nativo, 241 cuadros recorrido y fallback fog.
No VUID/SYNC-HAZARD observado. Control A/A muestra deriva con el estado
(1080 native 99.99306% dentro2, 900 base 98.87235%; estática base
99.98645%, estática candidato 95.70476%, 4K estático 96.31424%).
En estática contorno contra referencia 4K promedio B2 10.26977→E2
10.01504 RGB MAE; global 1.99113→1.98652. En recorrido contra 1080
nativo MAE .77808→.78509, no mejora. Fog B/E 99.06911% dentro2,
no alegar igualdad exacta. La guía no distingue interfaz de textura.

Perfil 361 cuadros en corredor real (wall FPS, p95/p99 calientes):
| modo | FPS | p95 | p99 | max | cuadros>16.67ms |
|---|---:|---:|---:|---:|---:|
| B1 |88.28|14.449|15.235|15.527|0|
| E1 |88.06|13.513|13.988|15.198|0|
| E2 |87.24|14.488|15.090|17.124|1|
| B2 |87.16|13.938|15.166|16.290|0|
Media B 87.72 vs E 87.65 FPS; p99 15.2005→14.539 pero max con un
cuadro excedido. Ultimo upscale B .1752/.1449 ms, E .2563/.2566.
No promocionar por falta de mejora reproducible del juego y deriva.
Guardar método como candidato y siguiente: muestras reales selectivas
sobre fixture geométrico GPU, CPU sólo propone máscara conservadora.
Evidencia No incluye/PIXEL-EDGE-20270101-130000.
