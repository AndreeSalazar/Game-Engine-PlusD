# GI-PROBE-REGION-01 — dependencias persistentes de sondas

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
29 diciembre 2026. Autor del proyecto Eddi Andreé Salazar Matos.
Laboratorio GI-Adaptativo-01, master intacto. Experimental opt-in.

## Contrato
El carril de irradiancia ya contiene sondas de mundo con posición,
radio, color, dirección y fuerza. La CPU calcula al cargar la escena
una máscara de oclusores por sonda: un AABB solo puede interrumpir el
trayecto si intersecta la esfera de influencia ampliada 0.25m
(offset receptor 0.035m + protección numérica y del slab con ejes
pequeños). Coordenadas fuera de ±4096m conservan todos los oclusores
correspondientes. La máscara se recalcula con los probes y las cajas
de la escena al instalar el paquete; no depende de la cámara, ni del
recorrido de Rei. No se cachea visibilidad por receptor ni radiancia.
No utilizar para oclusores dinámicos que no estén representados en
los 16 proxies existentes; la actualización del paquete es obligatoria
si cambian sus cajas o la sonda. Las luces locales y el humo conservan
su ruta original. El shader visita los bits válidos en orden ascendente
y mantiene el mismo slab test, con fallback ante datos no válidos.

PLUSD_PROBE_REGION_MASK=1. Se almacena máscara+1 en color.w (antes
reservado). Cero selecciona ruta anterior. 16 bits codificados sin
pérdida en f32; no nuevos buffers ni bytes de GPU. No es nueva GI
física, sino un índice del transporte de sondas existente.
Sector de combate: 7 sondas y 16 cajas, 28/112 relaciones candidatas
retenidas, 75% menos (no 75% menos trabajo GPU total).
Clasico.scene.json estático: análisis de coordenadas 31/112.

## C02 — copia privada estática
tools/probe_region_fixture.py crea QA-Probe-Region-Static desde
QA-Encuentro-02 (sin cambiar original), dos cámaras con playback=0,
Rei congelada, sin misión ni lluvia ni sombra local especial.
RTX 3060 1080p LV12, 24 cuadros. Mismo índice con ambas cámaras.
| Cámara / vista | RGB8 exacto | max | px >2 |
| --- | ---: | ---: | ---: |
| WorldA normal | 99.805363% | 1 | 0 |
| WorldB normal | 99.857784% | 1 | 0 |
| WorldA sondas | 98.611883% | 1 | 0 |
| WorldB sondas | 99.967593% | 1 | 0 |
| WorldA sondas repetición A/B | 99.777488% | 1 | 0 |

WorldA vista sondas A/A 99.863764% y B/B 98.679446%, máximo 1.
Primera comparación de sondas WorldA no llega a 99% exact, repetición
sí; variabilidad de un LSB documentada, no ocultada. S17 sin sondas
100% exacto. Sector dinámico A/A solo 47.39593%, máximo201;
no sirve como prueba C02 exacta. Sin VUID ni errores de validación
en capturas exitosas. La prueba CPU de 262144 pares segmento/caja
y casos límite conserva todos los oclusores observados.

## C06 piloto GPU real
A/B/B/A, 120 warmup + 240 samples, 1080p IMMEDIATE. GPU profile aparte;
media últimos cuatro reportes por ejecución del pase Scene.
| escena | A FPS | B FPS | Scene A → B ms | tardíos A → B |
| --- | --- | --- | --- | --- |
| Static WorldA | 77.70 /89.11 | 92.01 /90.90 | 3.86566 → 3.39679 | 1 → 0 |
| Encuentro | 59.39 /62.30 | 67.49 /64.36 | 5.85723 → 5.33248 | 267 → 111 |

Encuentro medias 60.845 → 65.925 FPS (+8.35% indicativo);
Scene -8.96%; compose 8.03148→8.10619 ms, planar 0.75031→0.73875.
Static medias 83.405→91.455, primer A disperso; Scene -12.13%.
No C06 completo ni aprobación master. Esta variante muestra señal
positiva corroborada por Scene, repetir examen formal con hardware
estabilizado y C03 dinámico antes de promover.

## Ubicación de memoria, Windows
Trace de una ejecución aparte: el paquete SceneProbeData + luces
de área de 16640 bytes se mapeó al type 3, heap 1, flags 6
(HOST_VISIBLE | HOST_COHERENT sin DEVICE_LOCAL). El índice está
alojado en el búfer persistente GPU-accessible, NO se ha certificado
VRAM dedicada. Próximo candidato: buffer uniforme DEVICE_LOCAL con
subida una vez y cambios parciales por cmd_update_buffer, fallback
si no hay tipo/espacio, comprobar heap/flags, C02 y tiempos.
Evitar afirmar que llenar VRAM = más FPS; la residencia importa si
reduce acceso o transferencias, no por el volumen ocupado.
Evidencias privadas GI-PROBE-REGION-01.

## Verificación
SPIR-V Vulkan 1.3 validado; 60 pruebas backend + 163 bin = 223
aprobadas, un microbench ignorado previo. Clippy -D warnings
y check sin preview aprobados.
