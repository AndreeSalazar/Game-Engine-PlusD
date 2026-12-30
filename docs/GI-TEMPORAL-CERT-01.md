# GI-TEMPORAL-CERT-01 — memoria alterna certificada

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
29 diciembre 2026. Autor del proyecto Eddi Andreé Salazar Matos.
Laboratorio GI-Adaptativo-01. Master intacto, opción experimental apagada.

## Contrato
Con PLUSD_RADIANCE_HINT válido y PLUSD_RADIANCE_TEMPORAL=1, el cache
prepara fuentes por teselas como antes (PLUSD_RADIANCE_COMPACT=1
opcional) y puede omitir la preparación del siguiente cuadro, nunca
dos seguidos. Requiere que el carril de sombras realmente reutilice
sus imágenes (PLUSD_SHADOW_CACHE=1) y coincida la firma bit a bit de
cámara, parámetros daylight, paquetes de cascadas, plano de agua y
flag exact-zero. La firma vive en SceneFrame y se pierde al recrearlo.
La preparación guarda la luz partida HDR anterior. Al consumir el
ticket, cada tap valida alpha del cache y bits de geometría, HDR y
luz partida actual contra el cuadro anterior. Un solo cambio en
esos datos fuerza sourceRadiance original para ese tap. Receptor,
facing, alcance, oclusión y reflectancia siempre actuales.
El descriptor 12 del pipeline de preparación sigue siendo la lista
de teselas, y en composición temporal pasa a ser luz previa.
No hay lectura/escritura de la misma imagen simultánea; se conserva
la historia hasta terminar el consumidor y se publica después.
Cambios de cámara/luz/sombras, ausencia de previo o modos diagnósticos
impiden reutilizar. Las copias y validación cuestan tiempo y memoria:
RGBA32F radiancia 31.64 MiB, luz previa RGBA16F 15.82 MiB, hint 0.49 MiB
a 1080p (payload, no total real de VRAM); ~47.96 MiB adicionales.

## Prueba C02 (RTX 3060, 1080p, LV12, 120 cuadros)
Shadow cache S17: 1 redraw y 119 exact hits.
| Caso | preparaciones | intentos temporales certificados |
| --- | ---: | ---: |
| S17 C | 60 | 60 |
| Multi C | 60 | 60 |
| S17 C sin shadow cache | 120 | 0 |
| Encuentro C dinámico | 120 | 0 |

Un intento de cuadro significa que se omitió el prepass; no es un
contador de aciertos de cada tap. En encuentro 120 shadow redraws y
cero hits. El fallback del modo temporal presente prepara cada cuadro
como la versión de caché espacial (no lo confundir con modo A).
S17 A/B/C, C fresco cuadro119 y C sin shadow cache: 100% RGB exacto.
Multi A vs C 99.689815% exacto, máximo 2, cero píxeles >2.
Sin VUID ni Validation Error observados en los ocho logs.
Los cuadros de encuentro no son deterministas para C02 píxel a píxel.

## C06-U piloto
S17, 1080p, 120 warmup + 240 samples, A/B/C/C/B/A, shadow cache igual
en los tres casos; A sin cache radiancia, B compact same-frame,
C compact temporal. FPS de medida separada de GPU timestamps.
| modo | FPS (dos corridas) | media | Compose ms | History ms | suma ms |
| --- | --- | ---: | ---: | ---: | ---: |
| A | 111.00 /112.33 |111.665|4.6173375|0.1540625|4.7714|
| B | 112.09 /112.25 |112.170|4.6574250|0.1691125|4.8265375|
| C | 105.67 /105.32 |105.495|5.1387250|0.1914125|5.3301375|

Composición incluye prepass; media últimos cuatro reportes por cada
corrida de profile, no sumar FPS profiled. C reduce prepass nominal
50% pero cuesta +11.7% en Compose+History contra A y pierde ~5.5%
FPS. No se demuestra ahorro en el coste total, no se promueve.

## Decisión Ley de Ingeniería
La reutilización es técnicamente posible sin pérdida visible en
las escenas controladas, pero la validación repetida por receptor
es más cara que volver a calcular. No invertir más en caché por
píxel de pantalla antes de reformular. El siguiente candidato debe
evaluar radiancia persistente en coordenadas del mundo, con
regiones de dependencia e invalidación (geometría, material,
iluminación, oclusores); separar señal estática/dinámica y conservar
fallback. Probar calidad C02 y coste total C06, no ocultar regresiones.
No promover a master. Evidencias privadas GI-TEMPORAL-CERT-01.

## Verificación
SPIR-V Vulkan 1.3 válido, 58 backend + 163 bin = 221 pruebas
aprobadas, un microbench ignorado previo. Clippy -D warnings y
check sin preview aprobados. present.rs 989 y passes.rs 994 líneas.
