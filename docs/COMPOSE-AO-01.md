# COMPOSE-AO-01 — candidatos de oclusión ambiental

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
Fecha 2026-12-29; autor del proyecto Eddi André Salazar Matos.
Laboratorio GI-Adaptativo-01, sin promoción a master.

## Contratos
PLUSD_COMPOSE_AO=1: omite una banda si bandFade == 0; para valores
finitos válidos, sum*bandFade*bandStrength no contribuye a obscurance.
PLUSD_COMPOSE_AO=2: tabla constante de 24 direcciones cos/sin y sqrt(u)
en binary32, manteniendo spin, multiplicación, round y orden de taps.
No es prueba de equivalencia con trigonometría aproximada del GPU.
No se reduce muestra, resolución ni banda de radio positivo.
Modo 0 default. Bits 11-12; perfil de familias conserva bits 8-10.
No activa el candidato si night_vision_amount != 0 (conserva fracción).
Los modos se midieron separados; no se combinaron.

## C02, 24 cuadros, entrada fija, 3 escenas
| resolución | modo1 RGB exacto / max / >2 | modo2 RGB exacto / max / >2 |
| --- | --- | --- |
| S17 720p | 100% / 0 / 0 | 99.998047% / 3 / 1 |
| S17 1080p | 100% / 0 / 0 | 99.998312% / 4 / 1 |
| Multi 1080p | 99.949894% / 1 / 0 | 99.935089% / 2 / 0 |
Modo1 C02 local pasa; modo2 no pasa por el máximo de 2/255.
No atribuir diferencia a una instrucción sin medir, pero la tabla
puede modificar offsets cerca de un límite de round. Sin VUID observado.

## Piloto C06-U, 1080p LV12, IMMEDIATE, 120 warm + 240 muestras
Orden A/1/2/2/1/A separado por escena; no examen completo.
| escena / modo | FPS dos corridas | media | tardíos total |
| --- | --- | ---: | ---: |
| S17 A | 107.93 / 113.11 | 110.52 | 0 |
| S17 1 | 106.79 / 104.21 | 105.50 | 0 |
| S17 2 | 103.49 / 111.95 | 107.72 | 0 |
| Encuentro A | 64.15 / 65.68 | 64.915 | 65 |
| Encuentro 1 | 64.90 / 71.65 | 68.275 | 49 |
| Encuentro 2 | 66.40 / 65.43 | 65.915 | 62 |
Encuentro modo1 dispersión alta; no confundir con beneficio estable.

## GPU timestamps separados, composición, últimos 4 bloques por corrida
| escena / modo | medias por corrida ms | media total ms |
| --- | --- | ---: |
| S17 A | 4.552975 / 4.485675 | 4.519325 |
| S17 1 | 4.879300 / 4.795775 | 4.837538 |
| S17 2 | 4.433725 / 4.435375 | 4.434550 |
| Encuentro A | 7.703325 / 7.607325 | 7.655325 |
| Encuentro 1 | 7.734450 / 7.776700 | 7.755575 |
| Encuentro 2 | 7.628875 / 7.314050 | 7.471463 |
Modo 1 no mejoró composición; modo 2 aproximadamente -1.88% S17 /
-2.40% Encuentro, pero C02 falla y FPS no corroboran beneficio consistente.
No se promueven.

## Verificación
glslc + spirv-val Vulkan1.3 sin error; 55 backend + 162 bin = 217
pruebas, 1 microbench previo ignorado. Clippy lib/probe y bin limpio.
Check backend sin preview OK. Evidencia privada COMPOSE-AO-01.
Aplicar L10: dejar candidatos apagados. Cambiar a una intervención
estructural del rebote o reutilización conservadora de AO; evitar
seguir reordenando muestras sin demostrar valor.
