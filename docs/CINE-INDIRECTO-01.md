# CINE indirecto 01 — prueba de transporte secundario, NO PROMOCIONADO

> **Alcance de esta bitácora:** evidencia del laboratorio lab/gi-cine-01, no disponibilidad automática en master. Los interruptores experimentales descritos requieren esa rama de código; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md).
**Base:** 70311dc en rama experimental lab/gi-cine-01. Master intacto.
**Propósito:** añadir un rebote difuso real a partir de la superficie primaria PBR, con intersección en el BVH estático y evaluación de un emisor desde la superficie alcanzada. El estimador directo permanece separado conceptualmente, no se denomina Path Tracing completo.
- PLUSD_CINE_EMISSION=8 activa ocho muestras de emisión directa; PLUSD_CINE_INDIRECT=0 las conserva, 1 usa dos direcciones coseno de hemisferio y un siguiente evento; 2 usa 16 direcciones estratificadas y dos muestras de siguiente evento por hit. El segundo modo es una referencia experimental de calidad, no un presupuesto jugable.
- Alcance: materiales PBR estáticos con rugosidad >=0,35 y metal <0,55. Recupera color difuso/metal de triángulo autorado; rechaza trayectorias incompletas, no duplica un hit emisivo directo. No transporta reflejos especulares secundarios, transmisión, volumen ni actores dinámicos.
- El PDF coseno cancela el coseno/PI de la reflexión Lambertiana primaria; el siguiente evento pesa área/elección PDF, orientación y visibilidad. El limitador de muestras y el muestreo coherente fijo introducen sesgo, explícitamente experimental.
- La radiancia secundaria se suma hoy al canal de luz de escena, no tiene historial separado. Próximo objetivo de ingeniería: attachment dedicado de radiancia GI, profundidad/normal/material/ID/visibilidad y rechazo temporal, acumulación de muestras independientes y reconstrucción bilateral; reiniciar al cambiar geometría/cámara/material/luces. No usar el historial genérico de color como sustituto.

## Resultados observados
- Banco geométrico de dos paneles offscreen con cuatro triángulos emisivos, 32 tris totales, 25 nodos. Comparación Vulkan 720p modo directo, 2 y 16 direcciones indirectas, 24 frames exit0; los FPS cortos incluyen arranque, no benchmark.
- El primer rebote produce cajas/parches visibles de transferencia, especialmente con 2 direcciones fijas. La variante de 16 reduce los extremos locales pero conserva bandas y no se iguala a la referencia Cycles 96 spp/multirrebote. Eddi indicó correctamente que no ve un salto visual evidente.
- Información de calidad: cambio deliberado, no exigir igualdad de imagen. MAE RGB8 respecto a directo: referencia 2 direcciones 6,55 y máximo92; 16 direcciones 4,14 y máximo37. Diferencia pequeña globalmente, no medida de calidad física. Capturas y referencia: No incluye/GI-Adaptativo-01/CINE-Emision-01.
- Formato, Release, validación SPIR-V, 159/159 CPU del binario, 41/41 backend y Clippy sin avisos.
- Semáforo CINE: amarillo. Falla criterio visual/temporal C03 y aún no mide coste a 1080p en escenario real. No promover ni aumentar muestras indiscriminadamente. Priorizar reconstrucción de radiancia y un banco S17 donde el cambio se perciba en materiales, vidrio y manos, sin pérdidas de rendimiento.
