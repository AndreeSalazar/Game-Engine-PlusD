# VFX-SMOKE-TRAIL-01 — rastro de puntos con iluminación nativa Vulkan

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
Fecha 2026-12-29. Autor del proyecto Eddi André Salazar Matos.
Laboratorio GI-Adaptativo-01, master intacto. No requiere Blender.

## Contrato 0.1
SmokeTrail público y validado: origen finito acotado, radio 0.05..16m,
tiempo 0..4s, fuerza 0..1. Un emisor procedural en mundo, 48 instancias
en memoria temporal analítica (reconstrucción de la trayectoria, no historial
de partículas CPU). 96 triángulos, 288 invocaciones de vértice, 1 draw.
Se reutiliza el pipeline de partículas y la profundidad G-buffer.
Hasta 3 lámparas y 3 sondas de irradiancia ya disponibles; interpolación
radial y comprobación proxy de bloqueadores AABB (hasta 16). Color flat
por primitiva, sin consultar luces por fragmento. Los vértices del quad
repiten el cálculo: todavía NO es una caché por instancia/compute.
Fragmento: ruido de valor, radial, alpha y fade por profundidad.
No hay fluido físico, sombras volumétricas exactas ni scattering múltiple.
El render posterior a la composición no participa aún en todos los
efectos de cámara o postprocesado. Prototipo optativo, por defecto apagado.

## Prueba S17
PLUSD_SMOKE_TRAIL=0.38,1.04,0.83,0.18, PLUSD_SMOKE_TIME=1.2, fijo.
PLUSD_SMOKE_PROBES=0 neutral, 1 sondas; frame alterno tiempo2.4.
1080p, LV12, 24 cuadros, validación sin VUID.
A off es 100% exacto frente al control previo.
Off vs neutral: 147496 pixels distintos; neutral vs sondas: 142079
distintos, max20/255; sondas vs fase distinta: 178517 pixels distintos.
Estas diferencias son intencionales, no exámenes de equivalencia C02.
Capturas refined-A-off/B-neutral/C-probes/D-later. La primera versión
era demasiado densa y se ajustó tamaño, máscara, opacidad y luz acotada.

## Coste piloto, no comparación contra volumen de humo
C06-U IMMEDIATE 1080p, warm120, 240 muestras A/neutral/probes/probes/neutral/A:
FPS A108.25/102.63; neutral106.07/100.96; probes104.87/104.69.
Medias A105.44 neutral103.515 probes104.78, dispersión apreciable;
tardíos A0, neutral1, probes0. No atribuir mejora de FPS a luz.
GPU timestamps de composición separados, últimos 4 bloques:
A4.661500/4.648025; neutral4.964675/4.856050;
probes4.990100/4.946200 ms. Promedios A4.654763;
neutral4.910363; probes4.968150. Diferencia +0.313387 total con humo
iluminado; +0.057787 sobre neutro, en esta única pose.
No es costo aislado de la luz, ni predicción para múltiples instancias.
No hay benchmark comparativo contra un mismo humo volumétrico.

## Validación
Shaders snow.vert/frag glslc y spirv-val Vulkan1.3 OK.
56 backend +163 bin=219 pruebas, un microbench previo ignorado.
Clippy lib/probe y bin limpio; check sin preview.
Evidencia privada VFX-SMOKE-TRAIL-01.

## Siguiente
Validar cámaras/oclusiones, distancia y overdraw. Múltiples emisores
acotados y admisión por relevancia, después comparar GPU con un
volumen de referencia de apariencia equivalente. Considerar una
preparación GPU por instancia para no repetir luz seis veces/quad,
y selector de sondas por posición. No promover sin evaluación de
transparencia/orden y VFX temporal; no afirmar calidad AAA ni GI real.
