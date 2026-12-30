# H5-RVS07 - formato compacto de guias (16 B)

Autor de la idea LV/RVS: Eddi Andree Salazar Matos, 2026-12-30.
VERDE local: guias compactas y ruta nativa compacta. RVS fusionado sigue
sin superar el nativo compacto; no activar en produccion.

## Contrato de datos / consumo directo
Antes 48 B por pixel. Ahora uvec4 (16 B): profundidad f32 exacta,
normal octaedrica SNORM16x2, albedo lineal RGB10, ID de 31 bits y
proteccion de 1 bit. ID cero = fuera de receptor. Rechazar no finitos,
normal invalida, color fuera de [0,1], tag invalido. No buffer expandido
global; decodificar en registros al consumir. Mosaico mantiene anclas
en memoria compartida, no copias intermedias ni readback por frame medido.
Staging inicial del banco no equivale a productor GPU real; el futuro
G-buffer debe emitir directamente los 16 B.

1280x720: 44236800 -> 14745600 B de guias (-66.67%).
Buffers logicos del banco: 58982480 -> 29491280 B (-50%, 28.125 MiB menos).
No es VRAM global de juego.

## Examen RTX 3060
Mismos datos de RVS06, 20 muestras por ruta orden A/B/B/A (4 warmup),
A/A B/B exactos, comparacion contra nativo de guias originales.
Luces 8: extension de estres, no escena original. Son timestamps GPU
de calcula difuso puntual, no FPS ni costo de productor.

| Caso | Luces | Nativo original ms | Nativo compacto ms | RVS compacto ms |
|---|---:|---:|---:|---:|
| Smooth | 2 | .174336 | .089568 | .096032 |
| Gradient | 2 | .174560 | .089152 | .096224 |
| Smooth | 8* | .174240 | .091296 | .119296 |
| Gradient | 8* | .174496 | .091680 | .118720 |

Nativo compacto 47-49% menos tiempo que original. Tambien mejora el
candidato reconstruido frente a su version de guias originales.
Pero el nativo compacto gana en todas las filas; no promocionar RVS.
Error total vs nativo original: max .00000495/.00000677 (2 luces),
.00002647/.00002302 (8 luces); cero receptores por encima de 0.5% del
pico por caso. No prueba textura fina ni iluminacion temporal.

## Ley de admision medida
CostEvidence / choose_measured: 20+ muestras, misma carga y generacion,
calidad certificada, error finito dentro de presupuesto y ahorro minimo
3% tanto mediana como p95. No es sustituto de C06 global; evidencia negativa
o ausente deshabilita RVS y preserva LOD/VRS calificados. No calibrar
continuamente dentro del frame.

77 backend, 173 app, 16 RVS (266 aprobadas, una ignorada previa).
Clippy app, SPIR-V y validacion de sincronizacion sin mensajes observados.
Pruebas nativas GPU sin ventana, binario Release master y juego intactos.

Siguiente: productor de guias compacto en raster Vulkan, consumirlo sin
copia, comparar salida y costo total; RVS solo donde la carga completa
haga rentable la reconstruccion, no en un Lambert barato.
