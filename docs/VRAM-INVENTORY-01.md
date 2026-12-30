# VRAM-INVENTORY-01 — inventario de recursos Vulkan

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
29 diciembre 2026. Autor del proyecto Eddi Andreé Salazar Matos.
Laboratorio GI-Adaptativo-01; master intacto, sin cambios del render.

## Contrato
tools/vram_inventory.py procesa trazas existentes de PLUSD_VK_MEMORY_TRACE
con eventos alloc/bind/map/free. Sigue la asignación por (device,memory)
y su generación; separa flags DEVICE_LOCAL y heap; reconstruye picos
simultáneos y categorías según bind; detecta eventos huérfanos, huecos
de secuencia y duplicados vivos. No equivale a consumo total WDDM,
residencia física instantánea, presupuesto de driver o bytes PCIe.
Las sumas de picos por heap no son necesariamente simultáneas.
3 pruebas Python (reutilización de handle, atribución posterior, error
de doble free/hueco), sin construir ni abrir GPU adicional.

## Resultados en las trazas GI-PROBE-VRAM-01 (RTX3060 Windows, 1080p)
| Escena | Pico device-local MiB | Pico trazado total MiB | alloc/free |
| --- | ---: | ---: | ---: |
| S17 |165.52|173.45|42/42|
| Static |207.74|215.66|36/36|
| Multi |160.10|168.02|38/38|
| Encuentro |213.58|213.59|158/158|

Todos los recursos trazados liberados al final, no prueba de ausencia
de fugas no instrumentadas. En el pico local de Encuentro:
imágenes 214673408 B = 204.72 MiB; buffers 9277908 B = 8.85 MiB.
Los seis recursos de imagen de 17694720 B (16.875 MiB cada uno)
suman 106168320 B / 101.25 MiB. Concordantes con los seis HDR
RGBA16F creados en SceneFrame; raw por imagen a 1080p 16588800 B.
Dos imágenes de 22371328 B = 42.67 MiB concuerdan con atlas
PBR 2048² y seis mips (22364160 B raw cada uno).
Dos imágenes de 16777216 B suman 32 MiB, concordantes con mapas
de sombras de 2048² D32. Los nombres se infieren de tamaños y
código, no están etiquetados individualmente en esta traza.
JSON de inventario en evidencia privada VRAM-INVENTORY-01.

## Siguiente carril prioritario: historia residente sin copia
El cuello de composición medido no es falta de VRAM en este banco.
FrameHistory usa dos vkCmdCopyImage por frame (HDR y geometría):
2 * 1920 * 1080 * 8 = 33177600 bytes raw copiados por cuadro,
aprox 1.85 GiB/s de payload a 60 FPS, lectura+escritura nominal
3.71 GiB/s; NO medición de ancho de banda físico ni tráfico PCIe.
Cuando está habilitada captura temporal también hay copia de luz
partida en cuadros frescos. En vez de copiar, estudiar alternancia
de las dos parejas actuales: escribir A mientras historia B se
lee, e invertir al enviar el frame. Mantener vistas/descriptores
coherentes para compose, partículas y consumidores; no duplicar
imágenes ni leer/escribir la misma; restaurar historial inválido
al cambiar tamaño/recrear/cortar cámara, respetar fence y layouts.
Prototipo en carril aislado con fallback (p.ej. radiance experimental
y consumidores que aún no se alternen). C02, C03, GPU History/C06.
No esperar reducción del pico de VRAM solo por evitar copias.
La meta estándar es 60 FPS y estabilidad con perfiles equilibrados;
path tracing completo queda objetivo opcional Ultra, no una
afirmación de paridad demostrada con Cyberpunk Overdrive.
