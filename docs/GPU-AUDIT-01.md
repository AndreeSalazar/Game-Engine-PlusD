# PlusD GPU Audit 0.1 - Director de inspeccion

## Contrato y propiedad

**Hace:** inspeccionar dónde se gasta el presupuesto de GPU, ordenar candidatos y orientar el análisis de fuentes. **Consume:** logs existentes de consultas timestamp `PlusD passes_ms` y `PlusD post_slices_ms`; objetivo 30–240 Hz. **Entrega:** ranking por media, percentil 95 y máximo de medias de bloques de 60 cuadros, número de bloques sobre objetivo y semillas de navegación para SUPER GRAFO. **Existe:** para priorizar optimizaciones según coste observado, no según nombres de archivos o porcentajes de utilización. **Dueño:** `crates/plusd-gpu-audit`, binario CLI y `tools/profiling/plusd-gpu-audit.ps1`; los timestamps y recursos siguen siendo propiedad de `plusd-vulkan`. Hoja Rust sin dependencias ni unsafe, no enlazada al renderer / juego. El analizador no inicia GPU ni añade consultas, esperas, hooks o cambios de calidad al runtime. Usa Std para el CLI. No depende de SUPER GRAFO: la conexión es un protocolo de archivos y consultas locales optativas, no código copiado.

## Uso desde PlusD

```powershell
# analizar un log obtenido con PLUSD_GPU_TIMINGS=1; post opcional PLUSD_GPU_POST_SLICES=1
cargo run --locked --offline --release -p plusd-gpu-audit -- 'ruta-al-log.log' 75
# opcional, resolver rutas y dependencias con el explorador local existente
.\tools\profiling\plusd-gpu-audit.ps1 -Log 'ruta-al-log.log' -Hz 75 -SuperGrafoExe 'C:\ruta\ultra-carpetas.exe'
```

Cada log contiene un único run. El auditor mide la **media de bloques**, no inventa p95 de cuadros individuales. Se conserva la jerarquía: `scene` ya incluye geometry + path_filter; fuentes post son hijas de compose, nunca se suman al total otra vez. Detecta cobertura parcial, descarta la medición post incompleta, valida sumas, campos duplicados, NaN, negativos, presupuesto, límites y archivos de navegación; acepta esquema histórico 5 cortes y actual 7 cortes. Límite entrada 32 MiB / 100.000 bloques. El wrapper verifica SHA256 del registro antes/después, consulta `impacto` en las rutas propietarias principales y `shader` en las fuentes seleccionadas. SUPER GRAFO da referencias léxicas, no instrucciones GPU ejecutadas, ni coste por línea; propaga la indicación de truncamiento/no resueltos.

## Prueba de salida 01/01/2027

Ocho pruebas Rust aprobadas, Clippy -D warnings, fmt, Release y verificación de estructura de 24 paquetes. Validado con dos logs de captura de RTX 3060 ya guardados, 6 bloques de 60 consultas GPU cada uno, sin ejecutar nuevas ventanas. Objetivo 75Hz = 13.333 ms:

| Banco | GPU media | Compose | Scene geometry | Bloques sobre presupuesto |
| --- | ---: | ---: | ---: | ---: |
| H1 PBR Energy Original B1 | 14.6265 ms | 8.8150 ms (60.27%) | 5.2445 ms (35.86%) | 4/6 |
| GPU Slices B1 | 13.0228 ms | 5.6664 ms (43.51%) | 5.0300 ms (38.62%) | 2/6 |

H1 post base 8.8148 ms, 6/6 bloques válidos. En ese banco Bloom prácticamente desactivado; NO extrapolar ese coste a otros perfiles. Las dos mediciones son escenas/perfiles diferentes; no un A/B ni FPS físico. SUPER GRAFO impacto devuelve 49 rutas potenciales (1 directa, 48 indirectas) desde semillas; los shaders no tienen enlace léxico en esa consulta, por ello se usa la consulta especializada: compose 26 archivos, 94 funciones, terrain 32 archivos, 116 funciones, ambos con salida recortada. Candidatos de compose incluyen `sceneBounce` (8 sitios de textura, 2 bucles), SSR, AO/niebla; no atribuir los 8.815 ms a cualquiera sin medición separada. Evidencia local GPU-AUDIT-20270101-173100, `integrated-final.txt`, `graph-request.json`, `super-grafo-impacto.json`, `sg-*.json`.

## Maduración 0.2+

1. Timestamps por cuadro con identidad/generación y marca de completitud, sin añadir sincronización: reutilizar query pool existente y export opt-in; validar p95/p99 reales, distinguir coste GPU de intervalos de presentación.
2. Contratos de memoria: trazas de recursos / VK_EXT_memory_budget ya existentes, separado VRAM del tiempo GPU; cruzar vida por generacion, no sumar memoria compartida con dedicada ni inventar residente.
3. Navegación por grafos GLSL, SPIR-V y Vulkan Maestro con hash de build y archivo para marcar datos obsoletos. Integrar pruebas dirigidas (A/A y A/B/B/A), tolerancia visual, mismo hardware y perfil; no desactivar calidad por heurística.
4. Comparar escenarios CPU/GPU, picos y zonas estáticas/dinámicas (lightmaps, RT-LOD, clima, parkour). El crate observa y propone prioridades: quien modifica la escena es el propietario, no este inspector. No certifica la estabilidad 75/120Hz general.

## 0.2: auditoría por consulta individual (17:43 Lima)

`PLUSD_GPU_TIMINGS=1`, `PLUSD_GPU_POST_SLICES=1` y `PLUSD_GPU_FRAME_AUDIT=1` en una corrida diagnóstica breve. El timer existente copia sus resultados a un buffer CPU de máximo 4096 muestras; se emite al destruir el timer, no hay nueva query ni espera ni I/O por cuadro. Puede excluir el último submit si no se leyó con el fence existente (121 presentados, 120 consultas observadas). Versionado begin/end, stream/seq, total y subpases; el parser rechaza truncados, duplicados, gaps, totales inconsistentes, ticks fuera de orden y recreación durante captura. No confundir GPU p95 con intervalo de presentación. `--frames` exige explícitamente log individual; el modo legado conserva semántica de medias de 60.

Prueba: mismo binario Release SHA75F0C6DC0084A24C05F644E391095C00FD7D0ECFE8D13F6F2CD43EC029F3E6E1. Dos corridas A/B a 1080p en fixture Real437-Calibrated, 121 presentaciones cada una, 120 consultas individuales y 120/120 post válidos B, no VUID/SYNC, A no emite registros individuales. Capturas 100% dentro de 1 RGB8, MAE 0.001548. Los 30 promedios de bloque (8 pases y 7 post, 2 bloques) reconstruidos desde muestras individuales difieren como máximo 0.00004667 ms por redondeo. B GPU media 14.8233 ms, p95 17.1661, p99 17.2538, máximo 17.3216, 81/120 sobre 13.333 ms; compose 9.1710 ms (61.87%), geometry 5.1800 (34.95%), base 9.1709. A media 14.9551 ms, no comparar p95 de batches con p95 individual; una pareja no demuestra ahorro ni sobrecarga cero.

11 pruebas del auditor, 112 backend + 1 ignorada, cuatro timer reejecutadas tras la guarda; Clippy auditor limpio, backend Clippy requiere permitir dos lints por cuatro avisos preexistentes en software_rt.rs y vector_occlusion/graph.rs (no se modificaron). Release, fmt y prueba Vulkan realizados en worktree. Evidencia GPU-AUDIT-FRAME-20270101-174100. Uso: `cargo run --offline --locked --release -p plusd-gpu-audit -- <log> 75 --frames`. Reproducción de QA `tools/validation/gpu_frame_audit_qa.py`.

Próximo piloto: [RT-Baked 0.1](RT-BAKED-01.md), contrato de irradiancia estática por sector, no activado aún. Separar pruebas de coste y calidad visual para optimizar base de composición y geometría sin degradar el arte.
