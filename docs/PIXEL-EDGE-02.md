# Pixel Edge 0.2: muestras subpíxel selectivas reales, banco GPU
01/01/2027. Diagnóstico optativo; no modifica render de juego.

Carril: CPU calcula certificado conservador de tiles 16x16 a partir de
geometría analítica original y fase subpíxel acotada. GPU calcula color
de una o dieciséis muestras efectivas por píxel; entrega colores y contador.
Dueños rvs_probe/edge_samples.rs, edge-samples.comp, rvs_probe.rs y
rvs_exam.rs. Se reutilizan descriptores, contexto, timestamps y dispatch
del examen RVS, sin crear otro crate ni copiar cauce Vulkan. Máscara u32
por tile, 32640 bytes en 1080p. Un tile se marca si cruza un borde de
rect/círculo/alambre o si intersecta el cartel fino; nunca inferir ausencia
solo por esquina o distancia. Si no se puede certificar, 16 muestras.
Los dos modos comparten el mismo shader y la misma fase. Readback QA
solo tras idle; no hay transferencia de color por cuadro en runtime.
Los límites 1920x1080 y fase 0..15 evitan overflow y muestras obsoletas
por entrada; la máscara se construye dentro del examen para la misma fase.

Ejecutar release mediante `PLUSD_RVS_EDGE_SAMPLE_EXAM=1`,
`PLUSD_VK_VALIDATION=1`, `plusd-vulkan --rvs-gpu-exam`.
Sin esa variable se mantiene la prueba RVS histórica. Prueba CPU verifica
cada posición subpíxel y centro de tiles no marcados en 16 fases, parcial
127x73, y rechaza dimensión/fase inválida antes de Vulkan.

RTX3060, Vulkan 1.4.341, Release SHA
4510C7925344F5F479969487B35861BAE4CF71821FAEBA098B8B7B764AC0748B.
| Salida/fase | tiles selectivos | CPU máscara ms | muestras real/full | full GPU ms | selectivo GPU ms |
|---|---:|---:|---:|---:|---:|
|127x73/0|31|.001400|122416/148336|.011520|.012096|
|127x73/7|31|.001000|122416/148336|.012288|.011936|
|385x217/15|118|.003200|536665/1336720|.054528|.033312|
|1920x1080/0|618|.036600|4446720/33177600|1.119168|.201344|
|1920x1080/5|813|.036700|5195520/33177600|1.120768|.228192|
|1920x1080/10|813|.036900|5195520/33177600|1.120416|.228160|
|1920x1080/15|809|.047400|5180160/33177600|1.120512|.228128|

RGB exacto en todos los píxeles de los siete exámenes. En 1080p se
redujeron 84.34–86.60% muestras; coste GPU de dispatch disminuye 79.6–82.0%.
CPU y GPU tiempos separados; no incluye transferencias, creación de
pipeline ni escena general. Los casos pequeños pueden no ganar. Esto no
es FPS de juego, no es 4K/8K real por cuadro, no es antialiasing de todo
el motor; es una demostración real del contrato CPU-director/GPU-sampling
para una familia de primitivas y colores constantes. Para geometría real
se necesita certificado de cobertura proyectada, profundidad/oclusiones,
materiales, movimiento, partículas, HUD y fallback; no usar esta máscara
para assets arbitrarios. Siguiente piloto: triángulos proyectados con
profundidad/identidad, lista de candidatos por tile y prueba de disoclusiones.

Vulkan Validation no emitió VUID/SYNC. Examen RVS anterior 5 casos, GPU
exacto incluido 1080p (1.820.224 reconstruidos, 253.376 nativos, max0).
107 pruebas backend +1 ignorada, 244 aplicación; formato, ambos Clippy
con -D warnings, build release y headless (2 advertencias antiguas).
Evidencia privada No incluye/PIXEL-EDGE-20270101-130000.
Cobertura 900p previa [Pixel Edge 0.1](PIXEL-EDGE-01.md) no promovida.
