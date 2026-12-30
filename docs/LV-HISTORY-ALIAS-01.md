# LV-HISTORY-ALIAS-01 — historia por referencia, sin copias

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
29 diciembre 2026. Autor del proyecto Eddi Andreé Salazar Matos.
Laboratorio GI-Adaptativo-01. Experimental opt-in, master intacto.

## Contrato
PLUSD_HISTORY_ALIAS=1 alterna los pares HDR/History y Geometry/
PreviousGeometry que ya existen. El actual se escribe en el pase
Scene y se lee en Compose; el anterior se consulta como historia.
Tras queue_submit2 exitoso cambia el rol de los cuatro propietarios
junto a sus pipelines/descriptores, sin copiar píxeles. La siguiente
grabación sigue esperando el frame fence; los layouts de muestreo
se mantienen hasta la transición del destino del próximo cuadro.
Primer cuadro historia inválida, resize/reinstall crea nuevo SceneFrame;
si aborta una grabación pendiente, no se publican los roles y se
invalida la metadata temporal. Clear-only no publica roles. No hay
lectura/escritura simultánea sobre una imagen. Cero imágenes extra;
sí un pipeline de composición con descriptor alterno y un pipeline
de partículas alterno si se usa nieve/humo o VFX. Los descriptores
auxiliares sin planar/caché enlazan al HDR actual. La creación perezosa
de partículas prepara ambas vistas. No se toca código de shaders.
Si existe radiance_points experimental, conserva copias anteriores
porque sus vistas están fijadas; se avisa por log. Apagado por defecto.
PLUSD_HISTORY_ALIAS_TRACE=1 registra swaps confirmados y copias omitidas.
No usar ese trace para timing.

## Examen C02 y recursos
RTX 3060 Windows, 1080p LV12, 120 cuadros (S17 alterno impar119).
| caso | RGB8 exacto | máximo | px >2 |
| --- | ---: | ---: | ---: |
| S17 A/B par |100%|0|0|
| S17 A/B impar |100%|0|0|
| Static A/B |99.898872%|1|0|
| Multi A/B |99.402585%|2|0|
| Smoke A/B |100%|0|0|

120 cuadros de combate con alias/lifecycle normal, cero VUID y
240 copias omitidas al confirmar. Se probó humo con pipeline creado
tardíamente. S17 A/B trace: ambos 42 alloc/free y pico local
173548420 B, total trazado 181870612 B. No implica idéntico uso
privado del driver por pipelines/descriptores. 240 vkCmdCopyImage
omitidas en 120 cuadros; a 1080p payload 33177600B/cuadro, 1.85GiB/s
a 60 FPS (no tráfico físico medido). No se eliminan reflejos,
cálculos de luz ni historia temporal.

## QA de vida del recurso
QA-LV-Multi-Closed 108 cuadros, 18 capturas por ejecución,
visibilidad, ventana de índices, retiro y recarga, cámara móvil.
Sin errores de validación en controles ni candidatos.
Primera comparación 5/18 puntos bajo 99% exacto, mínimo 98.751447%
máx 2, cero >2. A/A mínimo 99.281829%, B/B mínimo 98.942323% con
3/18 bajo99; repetición A/B cruzada mínimo 99.347270% o 99.575955%
según control, las 18 sobre99, máx2 cero >2. Variabilidad de LSB
documentada; pruebas parciales C03 no son examen completo de historia.
Fallback con radiance_points explícito verificado: HISTORY_ALIAS
fallback sin VUID, nunca mezclar descriptores fijos y alternados.

## C06-U piloto
A/B/B/A 120 calentamiento + 240 intervalos, 1080p IMMEDIATE,
perfil GPU aparte; PLUSD_PROBE_REGION_MASK=1 ambos, otros experimentos
apagados. GPU History media últimos cuatro reports por corrida.
| Escena | A FPS | B FPS | History ms A→B | tardíos A→B |
| --- | --- | --- | --- | --- |
| S17 |113.99/113.41|113.74/113.83|0.133200→0.000000|2→0|
| Encuentro |64.74/64.28|64.39/65.01|0.2348375→0.0000125|120→91|

Medias FPS S17 113.70→113.785, Encuentro64.51→64.70 (+0.29%).
Compose S17 4.44370→4.48435, Encuentro8.185675→8.14855ms.
History se elimina prácticamente por completo; el timestamp residual
es cuantización/medición de pase vacío, no prueba de cero coste
global. FPS casi igual; positiva señal de frames tardíos pero
insuficiente para aprobar C06 completo. Ninguna memoria de imagen
nueva; dos pipelines pueden implicar coste de creación/caché del driver
(no medido). Candidato experimental no promovido.

## Próxima dirección
Separar descriptores alternos de un único pipeline si conviene
reducir creación/estado del driver y confirmar inicialización y
C03/C06 formal. Más rendimiento: concentrar en composición y consultas
de visibilidad de luces locales, no perseguir milésimas de History.
Mantener camino original de fallback y transparencia del examen.
Evidencias privadas LV-HISTORY-ALIAS-01.

## Verificación
67 backend + 163 bin = 230 pruebas aprobadas, microbench previo
ignorado. Clippy -D warnings y check sin preview aprobados.
Organización: SceneFrame constructor en frame_resources.rs (344 líneas),
present.rs 843, passes.rs 963. Máster intacto.
