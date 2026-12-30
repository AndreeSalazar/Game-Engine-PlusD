# COMPOSE-BOUNCE-COVERAGE-01 — auditoría de reutilización de emisores

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
Fecha 2026-12-29. Autor del proyecto Eddi André Salazar Matos.
Laboratorio GI-Adaptativo-01, master intacto.

## Contrato
PLUSD_COMPOSE_COVERAGE=1..16 registra el índice lineal del tap que llega
a evaluar radiancia en el slot band*8+i, sumando uno para reservar cero.
Modo17 registra recuento*15 en R, potencial fuente elegible (superset) en G
y receptor alcanzado en B. Se codifica cada byte mediante inversa sRGB,
solo swapchain sRGB 8 bits, menos de 2^24 pixels. Capturas PNG sin compresión
con pérdida, 1..120 cuadros, entrada fija, no se permite UNCAPPED/perfil.
Sin atomics ni escritura persistente en GPU. El diagnóstico omite overlays
de partículas posteriores y NO mide FPS ni calidad. El shader ordinario
no activa el audit. Rechazo real sin captura antes de ventana.
Fijo en 1080p, LV12, flags candidatos apagados y NW apagada.
Se capturan 16 slots y recuento, más controles de repetición 1/8/16/17.
Cada slot se obtiene en una corrida separada con la misma entrada,
no una lectura atómica simultánea de una sola frame.

## Evidencia RTX3060
42 capturas a 24 cuadros, 21 por escena, validación sin VUID observado.
Parser reproducible tools/compose_coverage.py (Python + Pillow).
- S17: 575,365 evaluaciones, 226,324 fuentes distintas observadas,
  349,041 repeticiones (60.664274%), ratio 2.542218. 225,491
  receptores con taps. 1,766,699 candidatos globales (superset).
  Cero diferencias en los cuatro controles repetidos y recuento exacto
  por pixel (0 mismatch), 0 IDs fuera de elegibilidad, rango válido.
  El máximo es 8 referencias por emisor.
- Encuentro: 1,339,385 evaluaciones observadas, 464,473 fuentes,
  874,912 repeticiones (65.32% aproximado), ratio 2.8837.
  513,038 receptores con taps. Recuento modo17 1,339,587,
  14,822 pixeles difieren en recuento y controles 197/84/32/12523
  pixeles distintos. 0 IDs fuera de rango/elegibilidad en mapa de
  control. Estos datos son mezcla de corridas, NO una frame exacta
  ni prueba determinista para combate. Exigir snapshot único para
  certificar Encuentro.

## Análisis de teselas (postprocesado de fuentes observadas)
| tesela | S17 pixeles cubiertos | Encuentro aproximado |
| --- | ---: | ---: |
| 4x4 | 303472 | 880992 |
| 8x8 | 397184 | 1073152 |
| 16x16 | 508288 | 1278848 |
| 32x32 | 659456 | 1491968 |
El pase denso de todos los 2,073,600 pixels (o todos los candidatos
globales) excede las evaluaciones que existen. No implementarlo a ciegas.
En S17, para 4x4 el payload teórico RGBA32F compactado es 4,855,552 bytes
y densidad 74.58%; para 8x8 6,354,944 bytes, densidad 56.98%.
No son asignaciones VRAM medidas, ni ahorros de FPS. Hay overhead de
clasificación, compactación, memoria y sincronización.

## Verificación
SPIR-V Vulkan1.3 validado. Default normal comparado con control anterior:
S17 100%, Multi99.796489% exacto, max2/255, 0 pixeles >2.
55 backend +163 bin=218 pruebas, un microbench previo ignorado.
Clippy lib/probe y bin limpio, check sin preview correcto.
Evidencia privada COMPOSE-BOUNCE-COVERAGE-01 (coverage.json/tiles.json/logs/PNG).

## Decisión L10 y siguiente fase
Se confirma repetición útil en S17, no se afirma rendimiento. Priorizar
marcado compacto de fuentes por pixel/tesela 4x4 (más que caché densa);
medir coste de marcado, compactación y barreras. Una única captura/lectura
de todas las fuentes por frame en combate debe sustituir la serie de
capturas separadas. No ejecutar caché de fotograma anterior sin prueba
de vigencia. No producir otra arquitectura hasta medir coste de selección.
