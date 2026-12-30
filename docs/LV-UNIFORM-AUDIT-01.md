# LV-UNIFORM-AUDIT-01 — qué trabajo repite CPU al enviar datos

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
29 diciembre 2026. Autor del proyecto Eddi Andreé Salazar Matos.
Laboratorio GI-Adaptativo-01. Sin cambio de master.

## Contrato
PLUSD_UNIFORM_AUDIT=1 instrumenta las 18 rutas de vkCmdUpdateBuffer
que escriben el paquete uniforme de escena (16640 B). Es un espejo
CPU de datos grabados, no lectura ni modificación de memoria GPU.
Cada palabra de 4 bytes tiene estado desconocido o bits exactos
conocidos; admite intervalos solapados y detecta palabras idénticas,
órdenes enteras repetidas y bytes de esas órdenes. Primera escritura
desconocida, inválida reinicia conocimiento. SceneFrame recreado
reinicia la observación. No se cambia ningún comando, barrera, shader,
recurso GPU ni condición de actualización. Apagado por defecto, sin
espejo asignado. Logs acumulativos por rango y total cada 60 cuadros.
No usar tiempo de ejecución del diagnóstico para medir FPS.

## Resultado real 1080p, LV12, RTX3060 Windows
PLUSD_PROBE_REGION_MASK=1 y PLUSD_PROBE_DEVICE_LOCAL=1, validation/sync.
| Escena (cuadros) | Órdenes | bytes | órdenes idénticas | bytes de órdenes idénticas | palabras idénticas en bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| S17 (120) |241|11776|237|11376 (96.60%)|11420 (96.98%)|
| Static (120)|360|21120|237|11376 (53.86%)|20464 (96.89%)|
| Multi (120)|240|11520|237|11376 (98.75%)|11420 (99.13%)|
| Encuentro (360)|1080|63360|313|15024 (23.71%)|57928 (91.43%)|

Sin rangos inválidos. Offset 0/48B pose previa: 118/120 repeticiones
en S17/Static/Multi y 0/360 en combate. Offset 16304/48B cascadas:
119/120 en estáticas, 313/360 en combate. Offset 14544/80B
cámara/hora: nunca igual completo en Static/Encuentro, aunque muchas
palabras idénticas. S17 tiene una actualización adicional de 256B
en áreas al inicio. La muestra de combate equivale a 176 B y 3
órdenes por cuadro; umbral de ahorro por órdenes completas apenas
41.73 B/cuadro y 0.87 órdenes/cuadro. No confundir 91.43% de bytes
idénticos con una mejora FPS ni con tráfico físico PCIe medido.

C02 control vs auditoría: S17 100% exacto; Static 99.911699% exacto,
Multi 99.877170% exacto (máximo 1 en ambos, ningún píxel >2).
Sin errores VUID/validation en siete logs; Encuentro no permite
comparación de imagen determinista por el movimiento.
Evidencia privada LV-UNIFORM-AUDIT-01/metrics.json, logs y PNG.

## Ley de residencia: siguiente candidato
En lugar de mantener un espejo de todos los 16640B para producción,
probar primero una firma de rango fijo de cascadas (48B) y pose
previa (48B) ligada a la vida del SceneFrame. Si los bits son
exactamente iguales y está certificada la escritura previa en ese
mismo buffer, omitir update y su barrera particular; primera vez
siempre escribir; cambios, resize/reinstall o invalidación fuerzan
actualización. Mantener reloj/cámara (80B) completos por ahora;
fragmentar palabras que cambian puede aumentar draw/transfer calls.
Medir CPU/Vulkan Prepare y GPU/C06 separado de auditoría, C02/C03.
Si el ahorro no compensa la comparación, mantener la ruta base.

## Verificación
64 pruebas backend + 163 bin = 227 aprobadas; microbench previo
ignorado. Clippy -D warnings y check sin preview aprobados.
Present.rs 993 líneas, passes.rs 975.
