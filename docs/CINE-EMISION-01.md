# CINE emisión geométrica 01 — piloto no promovido

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
**Base:** ba5ad5f en rama lab/gi-cine-01, checkout separado. Master intacto.
**Propósito:** demostrar iluminación real fuera de pantalla a partir de emisores de geometría y visibilidad BVH, conservando PBR de receptores.
- Contrato explícito cine_ray_group: todas las capas estáticas, misma residencia, un receptor ASH2 PBR y emisores ASH1. Grupo validado y liberado con sus capas; si falla la creación del paquete, fallback raster y no reintento por frame.
- BVH kind 2 conserva datos PBR constantes por triángulo y CDF ponderada por área × luminancia de emisores. Muestreo baricéntrico de emitentes, término cosenos/área/distancia/PDF, visibilidad geométrica (si agota presupuesto se bloquea). Sin fuentes puntuales inventadas en el banco de sala.
- PLUSD_CINE_EMISSION=0 construye el grupo de control sin evaluar emisión; 1/2/4/8 activa el estimador. 4/8 usa puntos coherentes compartidos para reducir granularidad. Limitador HDR de muestras atípicas implica sesgo deliberado. No es Path Tracing completo ni múltiples rebotes; actores dinámicos no son receptores de esta variante.

## Evidencia
- 159/159 pruebas del ejecutable, 41/41 del backend Vulkan, formato, Release, SPIR-V y Clippy -Dwarnings. 1 prueba de contrato PBR/CDF y 1 de residencia/validación agrupada, además de pruebas anteriores.
- S17: 18.875 nodos, 30.096 triángulos, 29.212 tris emisivos, 3.396.412 bytes. Acento fuera de cámara: 30.098 tris, 2 nuevos emisivos. Todas las capturas 720p nativas exit0; primera ejecución compiló pipeline en frío (15s), no se usa como benchmark.
- Banco control: 32 tris, 25 nodos, 4 emisores, 3.628 bytes. Activación ilumina pared/floor con color cian y ámbar y sombras de bloques. Desactivado conserva sala casi oscura. Capturas reales, sin point lights.
- Referencia Blender Cycles 96 muestras, máximo 8 rebotes, misma geometría y cámara. Distribución de luz similar a inspección visual, pero diferencias claras de sombras, rebote secundario, tono y ausencia de GI convergente. No afirmar paridad.
- 1080p S17 con acento, A/B/B/A 120 frames iniciales y 240 intervalos por toma: 0 samples 108.49/110.98 FPS, p95 10.723/11.109 ms; 8 samples 76.61/78.55 FPS, p95 15.660/15.743ms, p99 17.301/17.247 ms y 9 intervalos sobre presupuesto de 480. No cumple C06 estricta ni múltiples bancos; los 8 samples son experimental, no estándar.
- Evidencia en Game Engine PlusD/No incluye/GI-Adaptativo-01/CINE-Emision-01 (logs y PNG, referencia .blend).

## Decisión
AMARILLO. La luz geométrica y oclusión son reales, no un efecto de color de pantalla. Próximo: un rebote difuso secundario con la reflectancia PBR preservada, niega visibilidad incompleta, aislar su radiancia, comparar con Cycles, y después reservar/adaptar presupuesto por superficie y denoising temporal. No promocionar hasta cumplir Examen CINE, no push.
