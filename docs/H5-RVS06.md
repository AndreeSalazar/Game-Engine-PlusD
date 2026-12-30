# H5-RVS06 - shading selectivo residente y mosaico sin copia

Autor de la idea LV/RVS: Eddi Andree Salazar Matos, 2026-12-30.
VERDE prueba de consumidor y fallback GPU. ROJO promocion por rendimiento
del difuso puntual en este banco; conservar ruta nativa.

## Contrato
Las guias de cara/normal/profundidad de RVS05 y malla ASH2 real reconstruyen
posicion y albedo por triangulo; la radiancia capturada NO se usa como
entrada. Dos luces puntuales reales (4/8 son carga de laboratorio extendida).
Se evalua Lambertian directo, sin sombras ni especular, no terrain completo.
Buffers DEVICE_LOCAL: staging inicial y readback de A/A B/B solamente.
No subir/copy/readback intermedio por frame medido. 20 muestras por ruta,
4 warmup, orden A/B/B/A, timestamps Vulkan. Error en cada pixel vs shading
completo ejecutado con la misma funcion, no referencia RGB cuantizada.
Franja protegida obliga calculo nativo salvo ancla exacta.

## Dos despachos
640860 receptores -> 160160 anclas + 10678 fallback, 470022 reconstruidos.
73.34% menos evaluaciones de luz. Pero mediana 0.162752->0.226816 ms
(smooth, +39.36%), 0.163424->0.226784 (gradient, +38.77%).
Gradient: 244 pixeles exceden 0.5% del pico. No promover.

## FUSION / reflejo A -> C (regla de Eddi)
Un dispatch 16x16 produce anclas 9x9 en memoria compartida, comunica con
barrier de workgroup, consume directamente las mismas anclas y guias.
No buffer global de anclas (solo descriptor dummy de 16 B), no cmdCopyBuffer
en la ruta temporizada, no transferencias entre pases, ni CPU intermedia.
El halo se calcula: 202230 evaluaciones de ancla reales, no 160160 ocultas.
Protege cambios de albedo, contorno y contraste local; restaura nativo
cuando hay incertidumbre. Nunca mostrar negro como fallback.
Local logico 58,982,480 B con 2 luces, frente a 62,668,864 B de dos pasadas.
No equivale a presupuesto VRAM completo ni ahorro de juego.

| Caso | Luces | Anclas + fallback | Reconstruidos | Nativo ms | Tile ms | Delta |
|---|---:|---:|---:|---:|---:|---:|
| smooth | 2 | 326656 | 356274 | .174304 | .181216 | +3.97% |
| gradient | 2 | 305933 | 376997 | .174400 | .180640 | +3.58% |
| smooth | 4* | 328533 | 354397 | .173280 | .181856 | +4.95% |
| gradient | 4* | 309136 | 373794 | .173152 | .182208 | +5.23% |
| smooth | 8* | 345070 | 337860 | .172320 | .185088 | +7.41% |
| gradient | 8* | 320880 | 362050 | .173248 | .184192 | +6.32% |

* Carga controlada adicional, no luces del arte original.
Todas las variantes tile A/A y B/B exactas, sin mensajes VUID ni errores
sobre .5% del pico. En gradient 2 luces max error .00000076 contra
.00004929 antes de la guarda. Smooth 2 max .00000140. Efecto de fusion:
reduce penalizacion y reconstruccion segura, NO obtiene ganancia neta.
La GPU no es limitada por cantidad de evaluaciones Lambert en este banco.

## Proxima puerta
Elegir pasadas mas caras/medidas, compactar guias y calcular un presupuesto.
Mantener datos generados por GPU consumidos directamente en lugar de copiar;
solo crear buffers de staging cuando una entrada externa lo requiera.
Probar la integracion real con cero readback por frame, textura/movimiento,
coste completo y UNCAPPED. No aplicar al juego hasta ganar con calidad.
76 backend, 173 app, 15 RVS previas (264 acumuladas, una ignorada previa).
Clippy, SPIR-V valido y prueba RTX 3060, Vulkan 1.4.341.
Repo master y runtime oficial intactos, sin push.

Comando: --rvs-resident-exam <face-packet18.bin> <Fixture> [tile|tile4|tile8].
