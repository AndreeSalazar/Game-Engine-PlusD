# CPU-SHADOW-PREP 0.1 — rangos de sombra antes del fence

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
**Decisión:** candidato optativo, NO promover. C02 no aprobado; C06-U piloto sin ganancia demostrada.

- Qué hace: calcula bases/cámaras de luz y rangos de visibilidad conservadores de caster de CPU antes de esperar el fence existente.
- Qué come: geometría y bounds inmutables, identidad de malla, cantidad/ventana de índices, cámara y daylight; no lee GPU ni toca buffers en vuelo.
- Qué entrega: rangos exactos CPU y cámaras del mismo cuadro, consumidos después de la espera. Camera key de bits exactos + mesh ID/count/window; fallback legacy si no coincide, si la cota excede 2.048 mallas o 65.536 rangos/pase, si está activo cache/split estático, si modo shadow cull no elegible. La escena LV-GPU no cambia. No añade ni quita waits.
- Por qué: comprobar si parte del coste de CPU puede solaparse con la GPU anterior sin duplicar recursos.
- Dueños: pipeline/prepared.rs y mod.rs, present/shadow_prepare.rs, present.rs, passes.rs; frame_pacing.rs excluye oráculo de diagnóstico.
- Cómo: PLUSD_CPU_SHADOW_PREP=1 (apagado por defecto). PLUSD_CPU_SHADOW_PREP_QA=1 recalcula oracle legacy exactamente para compararlo y reporta, sólo diagnóstico.

## Evidencia
RTX3060, lab; QA-LV-Multi-Closed 108 frames modo12, validation/sync, 18 capturas por pasada. 900 selecciones exactas cotejadas contra legacy, 324 reportes de paso, cero VUID/Validation Error observados. Comparación visual A/B con oráculo min exact 96,9863% max3, 4 píxeles >2, 13/18 fallos. Capturas control A/A sin oráculo: min97,8658%, max3, 7/18 fallos. B/B sin oráculo min98,1241%, max3, 6/18 fallos; A2/B1-plain min99,0387%, max2, 0 fallos; demás A/B 11–15 o 12 fallos. La posición/rangos CPU son exactos en el banco, pero la puerta visual es inestable incluso en control; no atribuir causa ni aprobar C02.

Piloto UNCAPPED Measure IMMEDIATE, modo12, 1080p, 361 frames por pasada, warmup120/240 intervalos, A/B/B/A, sin captura, validación, oracle ni trazas. Misma calidad por escena; estándar S17 y high Encuentro. No es examen C06-U completo.

| Escena | A1 | B1 | B2 | A2 | Media A | Media B |
|---|---:|---:|---:|---:|---:|---:|
| S17 FPS |105.73|106.66|108.08|109.49|107.61|107.37|
| Encuentro FPS |73.26|62.52|72.04|63.77|68.515|67.28|

S17 -0,22%; Encuentro -1,80% con alta dispersión. p95 S17 A11,912/11,557 ms B11,902/11,516 ms; Encuentro A17,519/18,160 B18,335/17,770. Frames >16,67ms S17 A1 total/B0; Encuentro A130/B181. No hay mejora defendible. No promocionar ni combinar con otra candidata. Evidencia privada CPU-Shadow-Prep-01. Next: composición GPU por perfil validado, eliminar trabajo de contribución exactamente cero con una candidata separada.

216 pruebas (55 backend,161 binario) aprobadas, un microbenchmark ignorado. Clippy backend/probe/binario correcto. Experiment-only, no push.
