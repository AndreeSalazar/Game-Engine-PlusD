# GI adaptativa 01 — piloto CINE (NO PROMOCIONADO)

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
Consume geometría visible, material, radiancia y normales de la estimación existente de rebote de pantalla. Entrega la misma aproximación con límite de error acumulado de 0,0015 HDR lineal por componente. Modo 1 descarta contribuciones después de conocer material/facing; modo 2 prueba el rechazo previo a la lectura de material con límite conservador. El modo por defecto 0 conserva la ruta original. No es un trazador nuevo ni ReSTIR; el historial temporal actual todavía no conserva GI separada.

**Dueños:** rebote.glsl, compose.frag, present.rs y present/passes.rs. Modo experimental PLUSD_ADAPTIVE_BOUNCE=1 o 2. No amplía push constants; preserva bits anteriores y visión nocturna. Revisión base d690fbf, checkout separado. No se instaló ni se cambió el default de producción.

## Prueba de salida
- Formato, compilación Release offline, glslc + spirv-val y Clippy -D warnings OK.
- 158/158 pruebas Vulkan CPU. Los dos fallos iniciales se reprodujeron también en control d690fbf: recurso privado local omitido del checkout y CRLF en fixture comparado byte a byte. 9 recursos restaurados y LF normalizado solo en el laboratorio. No se cambió fuente original.
- 30.000 casos sintéticos por modo, límite de 0,0015 respetado; no son medidas de GPU.
- RTX 3060, cuatro comparaciones A/B/B/A por banco, 1080p, calentamiento 120 y 240 intervalos por ejecución (480 por modo), software. Sin captura durante benchmark. No equivale a prueba completa 3×3600.
- S17 v1: composición 4,804→4,397 ms, FPS 106,795→113,195, p95 10,458→10,524 ms; 0→1 sobre presupuesto.
- Encuentro v1: composición 7,224→7,032 ms, FPS 68,895→69,280; p95 16,680→16,310 ms, 26→13 sobre presupuesto.
- S17 v2 frente a v1: composición 4,518→4,493 ms, FPS 112,030→109,915, p95 10,878→11,506 ms.
- Encuentro v2 frente a v1: composición 6,786→6,045 ms, FPS 72,355→77,490, p95 15,723→15,858 ms, 2→4 sobre presupuesto.
- Comparación de color v1 a 720p en S17 y encuentro: 99,127% y 99,105% píxeles idénticos; error máx 2/255. V2 a 1080p S17: 99,004% idénticos, máx 2/255. No prueba todas las cámaras.
- Evidencia externa local: No incluye/GI-Adaptativo-01/GI-Adaptativo-Informe.json y logs. Pruebas analíticas en tools/validation/gi-bound-v1.py y gi-bound-v2.py.

## Decisión CINE
AMARILLO. No promoción automática por regresión de p95 en al menos un banco y duración insuficiente. Mantener las dos variantes opt-in. Siguiente: no repetir sin cambios; organizar contrato de BVH que admita PBR autorado y emisivos, realizar un rebote real estático fuera de pantalla con referencia, separar buffer de radiancia GI del historial de color y luego experimentar con reservorios, rechazando el historial al mover/destruir geometría. La ruta raster/híbrida se mantiene.
