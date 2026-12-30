# PlusD - bitácora consolidada del laboratorio cinematográfico y Linterna Vectorial
**Autor y dirección:** Eddi Andreé Salazar Matos. Corte de evidencia: 29 de diciembre de 2026.
**Master de partida:** 269abf3, incluye las mejoras de profundidad voxel, Vulkan y documentación de Astra. **Laboratorio:** lab/gi-cine-01, c49a2b7, 47 commits sobre la base común d690fbf. En el corte inicial el código experimental estaba conservado allí sin fusionar. Consultar el seguimiento de integración al final. Este documento conserva las decisiones, incluidos los experimentos negativos, sin publicar evidencia privada.

## Por qué existe el laboratorio
Blender es el director de arte; PlusD interpreta y ejecuta en tiempo real. No basta con que una imagen se parezca a cine: el motor debe respetar la vida del mundo, física, animación y luz, sin gastar recursos que no contribuyan. El criterio es reducir coste real sin degradación silenciosa. Mantener el estándar híbrido, rutas de respaldo y Ultra opcional. No hay afirmación de equivalencia con RenderMan, Unreal o Cyberpunk.

## Lo que construimos, qué pasó y qué falta
| Familia | Por qué / mecanismo | Evidencia y decisión |
|---|---|---|
| [GI adaptativa](GI-ADAPTATIVO-01.md) | Omitir contribución de rebote insignificante con cota conservadora, no reducir muestras a ciegas. | Candidatos experimentales; no prometer aceleración global. |
| [Emisión geométrica](CINE-EMISION-01.md) y [rebote secundario](CINE-INDIRECTO-01.md) | BVH, emisores ponderados y visibilidad fuera de pantalla, transporte secundario difuso. | Pilotos físicos y referencia Cycles; coste significativo, alcance PBR estático limitado. No Path Tracing completo. |
| [Linterna Vectorial](LEY-LINTERNA-VECTORIAL.md) / [plan LV-GPU](PLAN-LV-GPU.md) | Jerarquía, certificado por generación, atlas residente, listas indirectas y compactación de rangos; GPU decide visibilidad, CPU prepara cambios. | S17 225 ranuras -> 1 comando en banco; multimalla ocluida 42.768 -> 10.512 índices (-75,42%). No son FPS. 0.7.1 grafo de oclusores incremental demostrado localmente; pendientes dependencias y CINE global. |
| [CINE / UNCAPPED](EXAMEN-CINE-PLUSD.md) | Medir capacidad sin cap, con modo real de presentación y cadencia independiente. EXTREME LOAD mide SSD, preparación y primer control. | Pilotos IMMEDIATE aislados; faltan tres series de 3.600 intervalos, 10 min, escenas heterogéneas y carga extrema. |
| [Diagnóstico de GPU y memoria](VRAM-TRACE-01.md) | Trazar alloc/bind/map/free, presupuestos y fence/retiro; separar CPU, GPU y esperas. | Trazas locales verificadas, no ausencia global de fugas; C03/C06 pendientes. |
| [Sombras antes de fence](CPU-SHADOW-PREP-01.md) | Preparar lo que no depende de la espera del cuadro anterior. | 900 cotejos exactos; no mejora FPS confirmada. Se mantiene como ensayo. |
| [Composición](COMPOSE-FAMILIES-01.md) | Aislar coste de AO, PCF, rebote, sol e historial. | Diagnóstico identifica los pases dominantes. [PCF](COMPOSE-PCF-01.md), [huella rectangular](COMPOSE-PCF-RECT-01.md), [AO](COMPOSE-AO-01.md), [rebote cero](COMPOSE-BOUNCE-ZERO-01.md): resultados mixtos o sin ganancia, no promover. |
| [Cobertura](COMPOSE-BOUNCE-COVERAGE-01.md), [caché de radiancia](GI-RADIANCE-POINTS-01.md), [teselas](GI-RADIANCE-TILES-02.md) | Reutilizar radiancia del mismo cuadro donde corresponde; no confundir copia de color con luz válida. | Repetición de fuentes real, coste de prepass y memoria limitan beneficio. No promover. |
| [Observación temporal](GI-TEMPORAL-OBS-01.md) / [certificación](GI-TEMPORAL-CERT-01.md) | Generaciones exactas de cámara, luz, geometría y visibilidad. | Fijo reutilizable en banco; muy poco en combate, regresión de rendimiento del candidato. |
| [Rastro de humo](VFX-SMOKE-TRAIL-01.md) | Impostores con dispersión aparente, sondas y profundidad, sin simulación completa de fluido. | Piloto visual, no equivalente a volumen físicamente exacto. |
| [Máscaras regionales por sonda](GI-PROBE-REGION-01.md) | Limitar occluders por volumen de influencia sin omitir candidatos válidos. | 28/112 relaciones conservadas, piloto combate 60,845 -> 65,925 FPS (+8,35%) y escena GPU 5,857 -> 5,332 ms. Señal favorable; faltan C03 y C06 formal. |
| [VRAM local](GI-PROBE-VRAM-01.md) | Buffer de iluminación residente preferido sin map host. | Asignación local real, pero beneficio global no demostrado. |
| [Auditoría de uniformes](LV-UNIFORM-AUDIT-01.md) y [deduplicación](LV-UNIFORM-DEDUP-01.md) | Omitir escrituras idénticas con publicación tras submit. | S17 241 -> 4 llamadas en banco. Ahorro nominal no equivale a aumento de FPS. |
| [Inventario VRAM](VRAM-INVENTORY-01.md) | Medir pico simultáneo por recurso en vez de sumar bytes de todas las reservas. | Cuatro bancos, 160,10–213,58 MiB locales trazados; no incluye toda VRAM de proceso/controlador. Parser autónomo y pruebas incorporados en master. |
| [Reflejo directo A -> C](LV-HISTORY-ALIAS-01.md), [pipeline compartido](LV-HISTORY-SHARED-02.md) | Alternar recursos/paletas existentes después del envío, sin copia entre productor y consumidor. | 240 copias omitidas en 120 cuadros, History 0,133/0,235 ms -> casi cero; FPS global casi igual. Modo2 4/4 imágenes 1080p, sin VUID reportados. C03 dinámico no certificado por variación también en A/A. |
| [Leyes](LEY-DE-INGENIERIA-PLUSD.md) | L10 beneficio medido, L11 reflejo directo, L12 soberanía del tiempo. | Las dos últimas son propuestas documentadas; la corrección QA de reloj aún no implementada. |

## Estado de promoción
- Corte anterior: código conservado en lab/gi-cine-01 (c49a2b7); master consolidaba conocimiento y analizador de trazas. La integración posterior conserva rutas GPU experimentales sin promoverlas por defecto.
- 230 pruebas Rust del lab (67 backend + 163 binario) y Clippy limpios en fe29ebf; 1 microbenchmark ignorado. No equivale a aprobación de la combinación con todos los escenarios del juego.
- [Matriz de madurez](MADUREZ-PLUSD.md): C02 local no es C03 global; C01-C10, C06-U/S y C07-L según alcance. Objetivo mínimo GT 1030 2 GB 720p/30 raster, recomendado RTX 3060 12 GB/Ryzen 5600X 1080p/60; requisitos no anunciados ni garantizados.
- El hito de reloj de QA: entrada fija no es necesariamente tiempo fijo. El código usa elapsed_seconds fuera de replay; investigar con estado y reloj por número de cuadro, comparar A/A, B/B, A/B, y sólo después promover candidatos.
- Integración futura con el master: preparar candidato aislado desde master vigente, conservar cambios de Astra, ejecutar regresiones de control, mediciones de calidad/temporalidad/rendimiento pertinentes y acordar promoción por unidad. No activar experimental por defecto. Mantener rollback y no borrar ninguna rama.

## Registro de 47 revisiones del laboratorio
Las revisiones son referencias a evidencia local; los archivos de ejecución, capturas, assets privados y herramientas externas no se añaden al repositorio por este documento.

- ba5ad5f experiment(gi): bound adaptive bounce omissions and document cinema gates
- 70311dc experiment(cine): validated geometric emissive transport for authored groups
- 065dc87 experiment(cine): add one real secondary diffuse path and reference mode
- b9e58d2 CINE: recorte conservador por planos reales de perspectiva
- 17865d1 LV 0.1: jerarquia de recuperacion conservadora y Ley Maestra
- b59736b LV 0.1.2: admision por tamano y residencia, evidencia GPU
- 1846145 LV: registrar prueba fisica 0.1.2 sin promocion
- 6dccb73 LV 0.1.3: trazabilidad de seleccion y certificado optico conservador
- 7caed6e LV 0.1.4: encabezado LVH1 y memoria adaptativa por generacion
- cd30f31 LV-GPU 0.1: encabezado comprobable y consumidor indirecto residente
- 14a19ea LV-GPU 0.2: dibujo indirecto primario y oraculo de rangos
- 97a2641 LV-GPU 0.3: memoria residente y despacho cero por clave exacta
- 284d29f docs: plan maestro Linterna Vectorial GPU hasta 1.0
- 8a5d12f LV-GPU 0.4: compactacion ordenada con drawIndirectCount
- b629b42 LV-GPU 0.5: atlas espacial y seleccion adaptativa residente
- 35f9fdf LV-GPU 0.6: oclusion optica certificada en GPU
- a854c4a LV-GPU 0.6.1: oclusor externo revocable y prueba de ciclo
- 95b0105 LV-GPU 0.6.2: examen de cambios en una sesion Vulkan
- 2a44f5f LV-GPU 0.7.1: grafo incremental de fuentes opticas
- 2a3d4fa Examen CINE: puerta UNCAPPED FPS y cadencia estable
- 8cc4b0e C06-U: carril UNCAPPED y piloto de ruta critica
- 6ef007d Examen CINE: puerta EXTREME LOAD de preparacion y streaming
- c4f91f9 CINE COMPOSE-SUN: candidato exacto sin contribucion directa
- f2c3453 VRAM-TRACE 0.1: ciclo de vida observado de memoria Vulkan
- 3bfac60 VRAM-BUDGET 0.1: presupuestos dinamicos aislados de FPS
- 17c68c9 FENCE-TRACE 0.1: generaciones y retiro observados
- 8e9b503 CPU-SHADOW-PREP: candidato no promovido antes de fence
- 0109df3 Ley L10: beneficio medido antes de promover optimizaciones
- 88febd7 COMPOSE-PCF: omision exacta experimental de peso cero
- d24f7be COMPOSE-PCF-RECT: huella interior exacta experimental
- f44c373 COMPOSE-FAMILIES: diagnostico diferencial restringido a perfil Vulkan
- 1fd9715 COMPOSE-AO: bandas nulas y tabla espiral experimentales
- 08d4d19 COMPOSE-BOUNCE-ZERO: dependencias sin contribucion experimental
- 14ef243 COMPOSE-BOUNCE-COVERAGE: indices reales de fuentes y reutilizacion
- 3066c1d VFX-SMOKE-TRAIL: emisor de rastro iluminado Vulkan experimental
- 8d1253d GI-RADIANCE-POINTS: cache exacta por teselas con fallback experimental
- c664dff GI-RADIANCE-TILES: raster por lista activa experimental
- 3011d95 GI-TEMPORAL-OBS: medir estabilidad de fuentes entre cuadros
- 50055a4 GI-TEMPORAL-CERT: cache alterna con firma de luz y sombra
- 47d138b GI-PROBE-REGION: indice de oclusores persistente por sonda
- 16a2378 GI-PROBE-VRAM: paquete de escena local en GPU experimental
- 9dd5c45 LV-UNIFORM-AUDIT: medir escrituras identicas del paquete GPU
- f56032c LV-UNIFORM-DEDUP: certificar envios de pose y cascadas
- 97487b8 VRAM-INVENTORY: picos reales por tipo de recurso
- ea2f7d9 LV-HISTORY-ALIAS: alternar im├ígenes originales sin copias
- fe29ebf LV-HISTORY-SHARED: compartir pipeline y fijar matriz de madurez
- c49a2b7 Documentar L11 reflejo directo y L12 soberania del tiempo

## Seguimiento posterior a la consolidación (48.º hito)
49926fe - LV-TEMPORAL-CLOCK: reloj por identidad de cuadro en fixture.
432 cuadros presentados en cuatro tomas, 72 capturas y 72 comparaciones
RGB exactas (100%, max 0/255), A/A, B/B y A/B de copias vs alias modo2.
231 pruebas, Clippy limpio. C03 local de geometría/cámara en verde;
C03 global de juego, 1080p dinámico y C06 siguen pendientes.
[Contrato, método y evidencia](LV-TEMPORAL-CLOCK-01.md).
El hito se verificó en el laboratorio, sin promoción global.

### Relación con la base de Astra
La base de este laboratorio es d690fbf. La mejora de Astra aplica prepass
de profundidad para mallas opacas certificadas y memoria compatible local
para datos de entrada, conservando sombras/reflejos independientes.
En su banco de encuentro 1080p, la comparación de versiones fue
47,39 -> 74,10 FPS; sus tres tomas software de 3.600 intervalos
registraron 82,66 / 85,63 / 83,04 FPS y p95 16,063 / 15,669 / 16,303 ms,
235 intervalos tardíos de 10.800. No significa cero tardíos ni aprobado
el examen completo, ni que los FPS se sumen a nuestros pilotos.
[Diagnóstico y condiciones de Astra](PROFUNDIDAD-VOXEL.md).

## Integración de ambos worktrees
GI-Control-d690fbf corresponde a la base de Astra, ya antecesora de master.
Su archivo Muro.baked.json modificado localmente es producto de pruebas y
no se incorpora. GI-Adaptativo-01 conserva las 48 revisiones del laboratorio
hasta 49926fe. La integración conserva ambos historiales, la documentación
de master y las rutas experimentales opt-in; no elimina los worktrees
originales ni declara aprobado el examen CINE global. No cambiar el preset
estable ni anunciar Path Tracing completo. Consulta el documento
[INTEGRACION-LV-MASTER](INTEGRACION-LV-MASTER.md) para ver las verificaciones.
