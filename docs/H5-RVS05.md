# H5-RVS05 - luces locales y variacion de albedo

Autor de la idea LV/RVS: Eddi Andree Salazar Matos, 2026-12-30.
VERDE local sobre dos variantes del recinto CINE. AMARILLO render integrado
y costes completos. Se mantiene raster y se excluye radiancia estocastica.

## Dos variantes reales
Copia de la escena original, sin alterar el juego. Dos luces puntuales con
posicion/color/radio/flujo declarados. Variante smooth: materiales originales;
gradient: recolocacion de luces y albedo interpolado de vertices (no textura).
Misma camara y geometria: 6 IDs de cara, 640860 receptores; hasta 7158
colores RGB8 distintos por cara en smooth y 2236 en gradient.
Los canales difusos se capturan por Vulkan con specWeight=0; efectos
especiales de estudio/invierno no presentes en este recinto.

## Por que repetir el examen
El PNG de 8 bits sobre la compresion racional del HDR tenia una cuantizacion
apreciable. En smooth p95 .00004949 y 53773 errores sobre .5% de pico;
gradient p95 .00004006 y 66107. No aprobar por una salida imprecisa.
Se agregan modos 40..42: cada canal mapeado a 18 bits, tres digitos de seis
bits en RGB. Exportacion diagnostica, no buffer de produccion. A/A de R
exacta, guias verificadas por hash, misma camara/fixture. La reconstruccion
GPU coincide con el oraculo CPU, A/A byte a byte.

| Caso | No-ancla reconstruidos | p95 abs | max abs | >0.5% pico |
|---|---:|---:|---:|---:|
| Smooth | 473477 | .00000021 | .00000077 | 0 |
| Gradient | 473477 | .00000014 | .00000835 | 0 |

Pico .00753415/.00557274; el peor error equivale a .0102%/.1499%
del pico respectivamente, no porcentaje de calidad visual final.
160160 anclas en receptores y 7223 no-anclas nativos por guia en ambos.
Cuatro despachos .143712-.146112 ms; no mide shading ahorrado, guias,
transferencia, fallback ni composicion. Las texturas finas y movimiento
de camara/historia no se probaron, tampoco FPS.

## Siguiente
Construir un consumidor GPU residente que produzca anclas de iluminacion
selectiva con guias reales y calcule nativamente solo los rechazados.
Comparar costo total con shading nativo A/A B/B A/B, no confundir conteo
de anclas con ahorro. Conservar filtros especializados y proteger arte fino.

Reproduccion: tools/validation/rvs_face_capture.py con sufijo 1 y variantes
smooth/gradient, despues tools/validation/rvs_precision_capture.py.
Los 20 PNG capturados (6 por variante + 4 por variante de precision),
paquetes y registros se mantienen fuera de Git. Evidencia versionada.
172 pruebas de app (antes de extender IDs 40..42), 75 backend con IDs
actualizados, 15 RVS del hito previo. Clippy y Release aprobados. Sin VUID
observados; master y runtime intactos. Sin push.
