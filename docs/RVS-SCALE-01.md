# RVS salida espacial 0.1: resolución interna / externa
01/01/2027. Autor de la idea: Eddi Andreé Salazar Matos. Base 2e84291.
Piloto Vulkan acotado: apagado por defecto. No DLSS/FSR ni frame generation.

## Contrato
Dueños: present/spatial_scale.rs, frame_resources, upload, passes, pipeline,
shader spatial-upscale.frag, referencia CPU plusd-rvs/output_spatial.
PLUSD_RVS_OUTPUT_SCALE=5/6 o 1/2, entrada fija, 1..361 cuadros, validation
o perfil acotado. Candidato sólo raster compatible; el fallback es
SceneFrame nativo con su imagen HDR, geometry, depth, motion, light,
planar e historial a resolución de salida. Si la escala no es válida,
la combinación no está admitida, o falla la creación de recursos,
se conserva la ruta nativa; no se presenta un recurso incompleto.
No se mezcla con CINE, RVS live, RT real, vidrio, nieve, caché radiancia,
máscara VRS, alias historial ni pirámide Bloom en este primer piloto.
Resolución interna coherente entre productor, depth y copia history.
La salida es swapchain nativa, captura nativa, target de composición
interno con formato compatible. Reconstrucción 4 vecinos ponderados
por distancia y guías de profundidad/normal INTERNAS; no interpola
a través de discontinuidades. Vecino cercano como respaldo espacial
de baja resolución, no inventa una muestra nativa perdida; el fallback
completo es renderizar todos los píxeles en el perfil nativo.
History se publica después de que la salida haya leído geometry.
El director mide seis intervalos dentro de Compose, el último upscale,
incluido en compose y tiempo total; no esconder el costo.
UI/HUD y detalles finos aún pasan por imagen interna en esta ruta QA:
protegerlos nativamente y probar movimiento es pendiente antes de usar
como calidad comercial. El oráculo CPU NativeReference exige generación,
mismo workload, fallback exacto, calidad global y zona protegida,
movimiento comprobado; un solo cuadro no aprueba esa puerta.
Inspiración [FSR1 espacial](https://gpuopen.com/manuals/fidelityfx_sdk/techniques/super-resolution-spatial/)
y [FSR2 temporal](https://gpuopen.com/manuals/fidelityfx_sdk/techniques/super-resolution-temporal/),
no implementación de sus algoritmos. Parte de [Director temporal](DIRECTOR-TEMPORAL-01.md).

## Evidencia real 1080p (RTX 3060)
Release SHA 675F3636FCE4F669C853DADCACCBD364442EEF8893B46DC7B1C5903BEAF90571
(renderer probado; oráculo CPU añadido posteriormente, no cambia shader).
Copia L22, 361 cuadros por modo, último 4 bloques GPU:
| Modo | GPU total ms | Compose ms | Upscale ms | FPS instrumentado | p95 ms | p99 ms |
|---|---:|---:|---:|---:|---:|---:|
| A1 1080 nativo | 12.5013 | 5.47127 | 0 | 69.64 | 16.765 | 20.283 |
| B1 900→1080 | 9.62223 | 4.10058 | .21265 | 85.78 | 14.873 | 15.366 |
| B2 900→1080 | 9.48713 | 3.98533 | .18252 | 85.71 | 15.251 | 16.889 |
| A2 1080 nativo | 12.69516 | 5.57652 | 0 | 68.76 | 17.158 | 18.164 |
GPU A media 12.59823, B 9.55468 ms (-24,16%). No certifica 75/120
FPS estables ni campaña completa; perfil recorrido aislado.
Capturas A/B/Btrace/F 120 cada una con Vulkan validation. B y Btrace
reportan 120 cuadros a 1600x900 internos, salida 1920x1080. F pide
escala inválida 7/8 y captura EXACTA respecto A, SHA
EC8C479C30E8EEBA59B340A104BEC606A6EA942DCBEE6C5B1A4941BE18AF56C9.
B/Btrace idénticas (71631BA04BCF3F327C83D83764EF6582A96D30AD6124A600C8509F2D3ACA7BDA).
A/B: 92,2081% píxeles dentro de 2 RGB8; MAE 1,337569, p99 49, max243,
PSNR28,44dB, SSIM luminancia 8x8 .96017. Se preserva el estilo y
muchas regiones, pero las diferencias de detalle no son igualdad.
Traza Vulkan pico A 290846728 B; B 265123848 B: -25722880 B
(-24,53 MiB) íntegramente heap0 local (165737472→140014592 B);
otros heaps idénticos, cero asignaciones rastreadas pendientes.
No es residencia VRAM física.
## Ultra explícito
Preset ultra high, planar=true, raster, salida 1920x1080, sin cap.
| Modo | GPU ms | Compose ms | Upscale ms | FPS | p95 | p99 |
|---|---:|---:|---:|---:|---:|---:|
| Ultra A1 |12.51245|5.45392|0|69.76|16.903|17.297|
| Ultra B1 |9.48290|3.99205|.19878|86.26|14.799|15.756|
| Ultra B2 |9.65100|4.08022|.22230|84.57|15.589|16.408|
| Ultra A2 |12.70340|5.55065|0|68.77|16.980|17.397|
GPU A 12.607925, B 9.56695 (-24,12%). FPS 69,265→85,415.
Ultra selective en M81: requested=Selective, eligible_layers=0,
120 cuadros escalados, sin VUID observado. NO prueba de RT real.
## 1080p →4K
1920x1080 internos, swapchain 3840x2160 real, 120 cuadros cada A/B,
Vulkan validation: 17,30→43,81 FPS wall de captura instrumentada,
upscale .5058 ms, no es A/B/B/A ni cadencia comercial. A/B 4K:
91,8832% dentro de 2 RGB8; MAE 1,196184, p99 35 max245,
PSNR29,48dB, SSIM8 .96214. No confundir 4K de salida y nativo.
Evidencia local No incluye/RVS-SCALE-20270101-120600: capturas, trazas,
comparación real y perfiles. 2888 profile + 840 cuadros validation,
sin mensajes VUID/SYNC-HAZARD/Validation Error observados.
105 backend tests, 19 RVS tests, 1 ignorado previo; Clippy y Release.
El perfil optativo de 900p es prometedor; no activar por defecto.
Siguiente: presupuesto agresivo, RT real separado y reconstrucción de
composición selectiva con guías nativas y salida no reescalada en zonas
protegidas. Resistencia 30/60 al cierre.