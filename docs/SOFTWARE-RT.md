# Software RT · Vulkan sin aceleradores dedicados

El contrato siguiente corresponde al visor GLB. La [ruta para mundos voxel](LUZ-DE-MUNDO.md) comparte su BVH y añade una variante para una capa estática en proyectos ash.

**Hace:** añade sombras direccionales y reflejos de un rebote en props
opacos estáticos; no usa hardware de ray tracing ni una dependencia de RTX.
**Consume:** exactamente los triángulos, UV y atlas que usa el raster del
visor GLB. **Entrega:** un BVH compacto de cajas y triángulos, una variante
GLSL/SPIR-V del fragment shader y el modo híbrido seleccionable.
**Por qué:** SSR pierde información cuando la geometría está oculta en la
imagen. Mantener raster como camino principal y medir el coste real.
**Dueños:** present/software_rt.rs, present/upload.rs, pipeline/mod.rs,
shaders/scene/software-ray.glsl y el material de prop.
**Salida:** pruebas CPU, Clippy, Vulkan validation, contraste SSR vs BVH y
perfil A/B con idéntica geometría, cámara, iluminación y pipeline.

## Abrir y comprobar

Desde la raíz de PlusD (F7 alterna raster / híbrido; F1/F2 vistas; F3 luz;
F6 albedo; flechas órbita):

    .\tools\launchers\diagnostics\SoftwareRT.cmd

Para cualquier GLB opaco estático admitido:

    cargo run --release --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan -- --visor-glb "ruta/modelo.glb" --software-rt

Regresión reproducible (dos capturas independientes del framebuffer):

    pwsh -NoProfile -ExecutionPolicy Bypass -File tools/validation/assets/glb_software_rt_test.ps1

El fixture original incluye una placa roja tapada parcialmente por una azul,
un plano metálico pulido y uno mate de control. La reflexión roja de la zona
ocluida no se puede recuperar de la pantalla. Se compara el resultado de
caminar el BVH en el fragment shader con los mismos píxeles de SSR.

## Contrato y presupuesto

Rust construye una jerarquía binaria por mediana del eje mayor, hojas de
hasta cuatro triángulos; rango acotado de 65.536 triángulos, 100 m por rayo.
Se almacena en preorden con enlaces de escape, sin pila por píxel: 9 palabras
de cabecera, 10 por nodo y 20 por triángulo. La cabecera tag SWRT tiene cero
vértices animados en la cabecera histórica. Desde P4D el BVH se conserva en
un SSBO independiente, binding 9 fragment-only; binding 0 conserva la
paleta de poses vertex-only. No se aumenta el UBO de escena.

El modo posee su propio SPIR-V y visibilidad de descriptor; la variante
normal no compila los bucles de trazado. La prueba de desensamblado SPIR-V
en RTX 3060 encontró únicamente las capacidades Shader, ImageQuery y
DemoteToHelperInvocation; no RayQueryKHR, RayTracingKHR ni operaciones
OpTraceRay/OpRayQuery. No solicita extensiones de aceleración.

Cada rayo hace pruebas AABB y triángulo con aritmética GLSL normal.
Sombras: termina en el primer bloqueador de la luz direccional. Reflejos:
selecciona el hit más cercano, interpola UV y evalúa el atlas a LOD fijo,
con respuesta de luz directa y ambiente aproximada. Solo receptores
metálicos suficientemente lisos disparan rayos de reflexión.
Tras 1024 nodos sin terminar, la reflexión vuelve al color raster; no
se acepta un hit parcial como más cercano. Un rayo sin resultado deja
el raster intacto. No es todavía GI físicamente completa, luces de
área, refracción, transparencia, denoising ni path tracing.

La escena diagnóstica rasteriza la misma malla, sin reconstrucción cada
frame; el suelo auxiliar del visor no entra en el BVH. Rig, MASK,
streaming, geometría deformada y luces locales múltiples no se admiten
en el modo inicial. Para llevarlo al mundo real: buffer BVH independiente,
instancias por sector, actualizaciones de geometría y materiales con
máscaras, integración temporal y presupuestos de visibilidad. No activar
por defecto hasta verificar costo y estabilidad de Nieves y del juego.

## Evidencia 23/12/2026 (Lima, RTX3060)

Vulkan 1.4.341, 1280×720 release, validación activa en las capturas.
1248 muestras de rojo oculto encontradas por software RT; las 1248 fueron
miss en SSR y SSR dejó los píxeles iguales. Aumento medio de canal rojo
178,21/255. 1248 muestras del azul más cercano; 1066 muestras del mate
sin cambios de reflexión; 750 muestras de sombra, reducción media de
rojo 87/255. Retorno raster PNG y baseline SSR idénticos en toda la imagen. 158 pruebas ash.

Perfil release sin validación, PLUSD_GPU_TIMINGS=1, 60 cuadros de
calentamiento, 600 medidos por pasada, dos pasadas A/B por modelo.
Los dos modos instalan la misma variante y buffer; solo cambia material_view.

| Escena | Raster GPU p95 (ms) | Software RT híbrido p95 (ms) |
|---|---:|---:|
| 8 triángulos | 0,44 / 0,67 | 0,76 / 0,76 |
| Carta PBR 11.140 triángulos | 0,79 / 0,80 | 2,26 / 2,26 |

Carta PBR: pase escena p95 0,219 → 1,960/1,963 ms. No extrapolar estos
resultados a un mundo completo ni afirmar 60 FPS sostenidos. La
independencia del RT dedicado se verificó por SPIR-V y configuración,
no se dispone aún de prueba en tarjeta sin aceleradores.

Para repetir el perfil (cada archivo debe ser nuevo):

    $env:PLUSD_GPU_TIMINGS = '1'
    $model = 'projects/Test 3D World/Labs/PBR/Assets/Materials/Surface chart.glb'
    .\target\release\plusd-vulkan.exe --visor-glb $model --perfil-raster-rt 600 target/swrt-raster.json
    .\target\release\plusd-vulkan.exe --visor-glb $model --perfil-rt 600 target/swrt-hibrido.json

## P4D.1 - Separación del BVH y paleta (23/12, 13:58 Lima)

El paquete BVH se carga como segundo STORAGE_BUFFER exclusivo del pipeline
RT. Binding 0 permanece VERTEX, binding 9 FRAGMENT, pool agrega ambos
descriptores; los pipelines raster/sombra/composición no reciben el segundo
buffer. Terrain conserva su vida útil, sin alterar UBO. El constructor
rechaza BVH sin paleta y presencia del BVH fuera del flavor SoftwareRay.
Todavía no admite un rig y props opacos juntos en el BVH; ese es P4D.2.

- Gate tools/plusd.cmd -Offline -Backend ash: 158 tests, formato/Clippy PASS.
- SPIR-V release: OpDecorate %swrt Binding 9, capacidades Shader,
  ImageQuery, DemoteToHelperInvocation, sin RayQuery/TraceRay/AS.
- RTX3060 Vulkan 1.4.341 con validación, release 1280x720: 1.248
  rojo oculto, 1.248 azul nearest, 1.066 mate idénticas, 750 sombras,
  rojo +178,21 / sombra -87, raster retorno y control SSR PNG idénticos.
  No incluye/swrt-8ab6ea6d77e745bd8c8cb51d2f6576f5 y
  No incluye/swrt-control-8ab6ea6d77e745bd8c8cb51d2f6576f5.
- Debug RTX3060 validación, rig mixed 2 clips al nombrarlos; pesos
  mezclados y bandas texturadas correctos, retorno idéntico en ambos.
  No incluye/mixed-rig-regression-11b7009aef444e7d81e7c06eab6ae815.
No se midió otra vez perfil P4C ni se certifica coexistencia estática+rig.
