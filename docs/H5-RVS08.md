# H5-RVS08 - productor raster y consumidor directo sin copia

Autor de la idea LV/RVS: Eddi Andree Salazar Matos, 2026-12-30.
VERDE local: productor MRT real y consumidor compute de la misma imagen.
AMARILLO produccion, identidad general, materiales y estabilidad temporal.
ROJO activar reconstruccion para Lambert barato: nativo compacto gana.

## Flujo A -> C
PLUSD_RVS_LIVE=1 y diagnostico explicito rvs-live-native/selective/mask/raster.
No se activa por defecto. Raster escribe directamente RGBA32_UINT (16 B):
depth f32, normal oct SNORM16, RGB10, receptor/proteccion.
Solo material 438 del recinto auditado; resto ID cero, no se sustituye
color del mundo. El compute lee el mismo VkImageView con usampler2D;
barrera color-attachment-write -> compute-sampled-read; escribe resultado
RGBA16F, consumido por compose mediante storage-write -> fragment-read.
No conversion CPU, no copia del G-buffer, no staging de guias por frame,
no vkCmdCopyImage dentro del carril RVS. Lectura PNG solo para diagnostico.
La iluminacion usa puntos del uniform residente y camara real, difuso
puntual simplificado, no sombras ni especular: no reemplaza el PBR final.
El raster original sigue calculandose (carril de prueba, no ahorro total).
Recursos adicionales 16+8 B/pixel: 22118400 B (21.09 MiB) a 1280x720.
No equivale a ahorro de VRAM global. IDs de cara requieren fixture auditado.

## Imagen real RTX 3060 Vulkan 1.4.341
12 capturas GPU (cinco por variante y dos raster de control),
12 cuadros por captura, misma camara, validacion sincronizada, sin VUID observado.
A/A B/B exactos. RGB8 diagnostico 1280x720:

| Caso | Exactos / 921600 | Delta max | Anclas | Reconstruidos | Fallback |
|---|---:|---:|---:|---:|---:|
| smooth | 920691 | 1 | 160160 | 356072 | 124628 |
| gradient | 895921 | 1 | 160160 | 377053 | 103647 |

Fondo 280740 en cada variante. No confundir fondo del efecto con salida
negra del juego. Raster modo normal, master contra candidato con carril
activo: 921600/921600 exactos. Comparacion del difuso codificado solamente,
no certifica calidad HDR final ni movimiento.

## Perfil real de pases (no FPS)
Gradient, cap 0, IMMEDIATE, UNCAPPED profile, 241 cuadros por pasada,
A/B/B/A, sin captura, readback diagnostico ni validacion en medicion.
Media ultimos 2 bloques de 60 tras 120 calidos. Compute nativo .0503/.0505
ms; selectivo .08935/.09215 ms. Gana nativo. Geometria raster master
1.24475/1.26145 ms, carril activo 1.28235/1.26940 ms; coste extra
del productor en este banco y consumer .05065/.05085 ms.
No prometer ganancia de FPS: ahora mismo añade trabajo, no sustituye
una pasada costosa. Eliminar en futuro la evaluacion original solo
donde un contrato de coste y calidad lo apruebe.

77 backend + 173 app + 16 RVS del hito previo, 266 aprobadas, una ignorada.
Clippy sin advertencias; Release y SPIR-V validados; formato y estructura.
Master Release restaurado y runtime VOID WORLD con hash anterior intacto.
Siguiente: asignar identidad real por objeto/material estable, integrar
formato compacto a un productor ya existente sin duplicar G-buffer,
seleccionar pasadas caras y medir ahorro neto antes de C06/C07 globales.
