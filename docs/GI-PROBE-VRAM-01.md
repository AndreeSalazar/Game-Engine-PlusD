# GI-PROBE-VRAM-01 — residencia del paquete de escena

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
29 diciembre 2026. Autor del proyecto Eddi Andreé Salazar Matos.
Laboratorio GI-Adaptativo-01, master intacto, experimental opt-in.

## Contrato
PLUSD_PROBE_DEVICE_LOCAL=1 afecta únicamente al paquete uniforme con
SceneProbeData (16384B) + formas de luces de área (256B).
Se crea con UNIFORM_BUFFER | TRANSFER_DST y se selecciona memoria
DEVICE_LOCAL compatible; no requiere HOST_VISIBLE. El tamaño inicial
16640 bytes es múltiplo de 4 y <=65536; se inicializa una vez con
vkCmdUpdateBuffer, barrera TRANSFER_WRITE→VERTEX/FRAGMENT UNIFORM_READ,
submit en la misma cola y espera a que termine antes de usarlo.
El pool ya estaba drenado en install_material_surface. Los cambios
parciales posteriores por cmd_update_buffer conservan la sincronización
y fence existentes. Sin staging buffer ni map explícito del destino.
Si no hay tipo local compatible o dispositivo sin memoria suficiente
antes de enviar comandos se usa ruta host. PLUSD_HOST_BUFFERS
fuerza la ruta anterior. Otros errores (p.ej. dispositivo perdido)
se propagan; no se enmascaran. Por defecto apagado. No cambia shaders,
presupuesto u otros buffers.

## Prueba de ubicación — RTX 3060/Windows
| ruta | tamaño | memory type | heap | flags | mapas | frees |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Host | 16640 | 3 | 1 | 6 (visible/coherente) | 1 | 1 |
| Local | 16640 | 1 | 0 | 1 (DEVICE_LOCAL) | 0 | 1 |

Cuatro corridas por modo (S17, Static dos veces, Multi); los ocho
buffers mostraron las cifras anteriores y cada uno se liberó.
Evento uniform_local_init certifica la espera de la transferencia,
no la residencia física perpetua: Windows puede paginar bajo presión.
Encuentro 120 cuadros con validation+sync: DEVICE_LOCAL type1/heap0,
sin VUID observado. Override PLUSD_HOST_BUFFERS=1 verificado en
24 cuadros S17, type3/heap1, flags6. No se indujo OOM real.

## C02 — mismos shaders/índice de sondas en ambas rutas
1080p, 24 cuadros, LV12, PLUSD_PROBE_REGION_MASK=1.
S17 host/local 100% exacto; Static 99.446325%, repetición 99.984230%;
Multi 99.981964%, máximo 1, cero píxeles >2. A/A Static 99.774209%;
B/B 99.229408%, máximo1. C02 local pasa; todos los controles y
candidatos sin error de validación en logs. No se afirma C03 completo.

## C06-U piloto
A/B/B/A, 120 warmup + 240 samples, 1080p IMMEDIATE; A=host, B=local.
El índice regional queda activo en ambos. FPS de medida separada
de timestamps del perfil. Scene/Compose medias últimos 4 reports.
| Escena | A FPS | B FPS | Media A→B | Tardíos A→B |
| --- | --- | --- | --- | --- |
| Static |90.38/90.55|91.37/91.12|90.465→91.245|1→1|
| Encuentro |74.05/72.68|64.85/74.63|73.365→69.740|41→79|

| Escena | Scene ms A→B | Compose ms A→B | Prepare ms A→B |
| --- | --- | --- | --- |
| Static |3.434375→3.4220125|6.362475→6.296525|0.0244375→0.022975|
| Encuentro |5.0666375→5.227725|7.27245→7.8298375|0.026000→0.024525|

Static +0.86% FPS (pequeño, no suficiente). Encuentro disperso,
media -4.94%; Scene y Compose no corroboran ahorro. No promover
la ubicación por el piloto ni agregar VRAM para presumir rendimiento.
La asignación es correcta y no introduce pérdidas de imagen, pero
el paquete pequeño no constituye un cuello de botella por sí solo.

## Siguiente paso
Aplicar la ley LV-GPU a buffers persistentes que sí causen tráfico:
medir bytes y frecuencia por rango de actualización, separar
transformaciones/luces que cambian de datos constantes. No duplicar
el paquete entero ni mover otros buffers a ciegas. Si un rango
permanece idéntico, asegurar su generación y omitir escrituras
redundantes, conservando barreras de los que cambian. Comparar en
C02, C03 y C06 con los datos realmente alojados en VRAM.
Evidencias privadas GI-PROBE-VRAM-01 (placement.json, C02.json,
C06-pilot.json, trazas csv y logs). C06 completo pendiente.

## Verificación
62 pruebas backend + 163 bin = 225 aprobadas, un microbench previo
ignorado. Clippy -D warnings y check sin preview aprobados.
