# LV-UNIFORM-DEDUP-01 — certificar antes de reenviar

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
29 diciembre 2026. Autor del proyecto Eddi Andreé Salazar Matos.
Laboratorio GI-Adaptativo-01. Experimental, no promoción master.

## Contrato de residencia
PLUSD_UNIFORM_DEDUP=1. Dos rangos disjuntos del paquete SceneProbeData:
pose previa offset 0, 48B; cascadas offset 16304, 48B.
Se conserva una firma exacta por rango (bytes, sin tolerancia ni hash).
Una grabación mantiene firma pendiente hasta queue_submit2 exitoso;
otra grabación descarta pendientes no enviados. El frame siguiente
espera el fence como antes. Si coincide con la firma confirmada
del mismo SceneFrame, se omiten vkCmdUpdateBuffer y su barrera propia.
Primer acceso, dato cambiado o nueva generación de SceneFrame
(incluido resize/reinstall) escribe normalmente. No se reutiliza la
imagen de sombras ni se omiten otros updates; cámara/reloj, luces,
fracturas y otros rangos conservan ruta original. La CPU compara
48B por candidato, cero bytes VRAM adicionales. Auditoría optativa
separada de rendimiento; mide órdenes realmente grabadas, y
UNIFORM_DEDUP registra las omitidas. Desactivado por defecto.
El buffer de destino puede ser host o DEVICE_LOCAL; las pruebas
ensayan DEVICE_LOCAL, con índice espacial activado en ambos casos.

## Resultado de órdenes reales (RTX 3060, 1080p, LV12)
| Escena / cuadros comparables | A órdenes→B | A bytes→B | omitidas |
| --- | ---: | ---: | ---: |
| S17 /120 |241→4|11776→400|237|
| Static /120 |360→123|21120→9744|237|
| Multi /120 |240→3|11520→144|237|
| Encuentro /300 |900→647|52800→40656|253|

Encuentro: 360 cuadros presentados; candidato cambió de swapchain a
1920x1009 después de 300, por eso el comparativo acumulado usa 300
antes del reinicio de generación. Sin VUID ni Validation Error.
Pose dinámica: 300 escrituras y cero omisiones; cascadas 47 escrituras
y 253 omisiones. Cero rangos inválidos. El 98.34% de órdenes de S17
se omitió, pero el paquete es pequeño, no equivale a ahorro FPS ni
tráfico PCIe físico medido. El diagnóstico B no contabiliza
repeticiones completas restantes en las cuatro escenas.

## Examen de imagen, verificación de cambios
S17 100% RGB8; Static 99.799961%; Multi 99.964651%; máximo 1 en
los dos últimos, cero píxeles >2. C02 local aprobado, validación
Vulkan activada en los ocho runs; C03 completo pendiente.
Prueba CPU de abortar grabación antes de commit, cambiar bits,
independencia entre slots y primera vez de una nueva generación.
Capturas y logs en evidencia privada LV-UNIFORM-DEDUP-01.
No se certifica C06 ni FPS por contar órdenes.

## Próxima decisión
A/B/B/A con PLUSD_UNIFORM_AUDIT apagado, igual ubicación/índice
en ambos y carga del usuario ausente; perfilar Prepare y frame
p95/p99. Repetir cambios de cámara/resize en fixture de vida de
recursos. Si no reduce coste total, no promover. Luego revisar
otras transferencias más voluminosas (geometría, streaming,
deformaciones, luces) con trazas y presupuesto. No perseguir
diferencias diminutas en la transferencia del uniforme.

## C06 piloto ejecutado
A/B/B/A, 120 warmup + 240 muestras, IMMEDIATE 1080p, índice región
y DEVICE_LOCAL iguales, PLUSD_UNIFORM_AUDIT apagado. FPS de medida
separada del perfil GPU. Resultados:

| escena | A FPS | B FPS | GPU Prepare A→B ms | tardíos A→B |
| --- | --- | --- | --- | --- |
| S17 |104.94/113.89|111.16/113.30|0.020800→0.019575|1→0|
| Encuentro |65.27/66.49|64.91/66.54|0.024725→0.024650|49→38|

S17 medias 109.415→112.230, primer A disperso; la segunda A iguala
o supera B. Ahorro Prepare de ~0.0012ms. Encuentro medias 65.88→65.725,
Scene 5.16101→5.23075 y Compose 7.78441→7.89110ms. No hay evidencia
de ganancia global atribuible a dedup; conservar como experimento.
C06 completo pendiente. El usuario ha reportado un parpadeo de HDMI
anterior al candidato; no se atribuyó a VRAM, comprobación local
sin eventos de controlador encontrados, no modificar clocks/voltajes.
No iniciar carga GPU si el usuario está ocupado.

## Verificación final
65 backend + 163 bin = 228 pruebas aprobadas, microbench previo
ignorado. Clippy -D warnings y check sin preview aprobados.
present.rs 999 líneas, passes.rs 982. Master intacto.
