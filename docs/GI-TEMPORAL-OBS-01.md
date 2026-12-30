# GI-TEMPORAL-OBS-01 — observación previa a memoria de radiancia

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
29 diciembre 2026. Autor del proyecto Eddi Andreé Salazar Matos.
Laboratorio GI-Adaptativo-01; master intacto.

## Contrato
Modo diagnóstico PLUSD_COMPOSE_COVERAGE=18, solo entrada fija, captura
sRGB8, 1..120 cuadros y sin UNCAPPED. Consume HDR, geometría y las dos
imágenes de historia ya disponibles; no reserva memoria adicional.
Cuenta las llamadas reales que llegan a sourceRadiance por receptor:
R=total, G=geometría bit a bit igual a la anterior en el mismo píxel,
B=geometría Y HDR bit a bit iguales (incluidos los tags alpha).
Cada canal codifica 15 por tap, máximo 16 taps. Sin historia válida,
G y B quedan a cero. No cambia el cálculo ni habilita reutilización.
El modo normal sigue la ruta anterior. Parser tools/compose_temporal.py.

## Prueba de salida (RTX 3060, 1080p, LV12)
| Caso | consultas | geometría igual | HDR y geometría igual |
| --- | ---: | ---: | ---: |
| S17 frame 1 | 575365 | 0 | 0 |
| S17 frame 24 | 575365 | 575365 | 575365 |
| S17 frame 60 | 575365 | 575365 | 575365 |
| Multi frame 24 | 5109 | 5109 | 5109 |
| Encuentro frame 24 | 1339303 | 156395 (11.6773%) | 2462 (0.1838%) |

Cada fila es una captura independiente; no es un promedio de todos los
frames. Cero píxeles de diagnóstico inválidos. El techo para la regla
simple de igualdad de ambos G-buffer en la misma coordenada es alto
en poses fijas y casi nulo en el encuentro dinámico. No equivale a
una certificación de radiancia, FPS o ahorro de VRAM.
C02 normal contra GI-RADIANCE-TILES-02: S17 100% exact, Multi 99.935860%
exact, máximo 1/255, cero píxeles >2. Sin VUID ni Validation Error en
los siete logs. Evidencia privada: GI-TEMPORAL-OBS-01.

## Ley de ingeniería / decisión
La cámara continua no certifica que se pueda reutilizar una luz. Faltan
sceneLight, proyección/cámara exacta, estado atmosférico, parámetros
de luz y épocas de los mapas de sombras. El receptor debe comprobar
siempre visibilidad, distancia, orientación y reflectancia actuales.
No habilitar caché temporal por este conteo. Para S17 evaluar la
certificación conservadora (incluida luz partida y sombras); medir
coste de memoria/validación frente a cálculo base. Para combate,
investigar puntos persistentes en coordenadas mundo con invalidación
regional explícita y fallback; evitar historia por píxel sin
reproyección. Toda aproximación debe superar C02 y C06; no sacrificar
iluminación ni dejar rastros tras teleport, destrucción o cambio de luz.

## Verificacion
SPIR-V validado para Vulkan 1.3, 57 backend + 163 bin = 220
pruebas aprobadas, una ignorada previa; Clippy -D warnings y check
sin preview aprobados. Parser ejecutado con las cinco capturas.
