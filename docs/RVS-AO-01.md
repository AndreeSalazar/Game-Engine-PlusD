# RVS-AO 0.1: oclusión espacial guiada
01/01/2027. Autor: Eddi Andree Salazar Matos. Base Director Temporal 72b9a94.
Experimento archivado en lab/rvs-ao-01 (cb37211); código no integrado en master. Las opciones sólo existen en el candidato.

## Contrato
Reutiliza el productor post de Bloom y las dos ranuras de cache ya
existentes, sin crate/pool adicional. AO y Bloom son mutuamente
exclusivos en este piloto; Bloom prevalece si ambos se solicitan.
Modo PLUSD_POST_AO_RVS=1, sólo raster costero >720 líneas, normales y
profundidad nativas; imagen RGBA16F mitad de ancho y alto, hasta 64 MiB.
Binding 11 contiene las anclas AO (valor + estado), 12 alias HDR nativo;
bit30 del paquete compose + tamaños verificados distingue de Bloom,
donde ambos bindings son reducidos. No reutiliza historial temporal.
La oclusión original se calcula en el ancla (2x,2y), con capa mate 438,
distancia >=6m, normal válida. En consumo: sala exterior, sin pragmáticos,
noche especial ni diagnósticos. Cuatro anclas con pesos bilineales
compatibles por profundidad/normal y rango AO <=0,06; cualquier rechazo
ejecuta AO original. Capa 438 NO certifica identidad de superficie:
este es un criterio geométrico local aproximado, nunca prueba de igualdad.
Protección de Rei, húmedos, bordes, discontinuidades y resto de materiales.
No usar para SR general. Oráculo CPU en plusd-rvs/ao_spatial; no duplicar crate.
PLUSD_POST_AO_RVS_QA=1 sólo en validación acotada, entrada fija y <=120
cuadros, sin UNCAPPED. Verde = reconstrucción, rojo = elegible rechazada,
resto = no elegible/otros colores de escena. No afecta ruta comercial.
Para medir tiempo, la etiqueta post_slices_ms bloom designa el mismo
intervalo del productor precompute, sea AO o Bloom.

## Referencias
[AMD CACAO](https://gpuopen.com/manuals/fidelityfx_sdk/techniques/combined-adaptive-compute-ambient-occlusion/):
oclusiones a menor resolución, filtros sensibles a geometría.
[Intel XeGTAO](https://github.com/GameTechDev/XeGTAO): guías y bilateral.
[Director temporal](DIRECTOR-TEMPORAL-01.md) y RVS previos H5-RVS01–09.
Implementación propia sobre AO existente, no copia del algoritmo de AMD/Intel.

## Evidencia 01/01
Release SHA 78B22329B0FB715B491DDCC0E8C8AB31E8CA73004F534D2987265CA9DED311CB.
Q/A/B 120 cuadros cada uno 1080p MERIDIAN M81, validación Vulkan, entrada
fija + comparar paseo. Q/B: 120 productores registrados. Sin VUID,
SYNC-HAZARD ni Validation Error observado.
Q: 811180 verdes/239582 rojos, total 2073600 píxeles:
39,1194% pantalla reconstruida y 77,1992% del área elegible.
A/B RGB8: 99,8003% dentro de 2, MAE 0,031752, máximo 15.
En máscara verde: dentro de 2 99,4895%, MAE 0,081166, máximo 15.
Rojo y resto: 100% exactos, max0 (mismo cuadro reproducido).
Perfil L22 1080p high A/B/B/A 361 cuadros por pasada, medias de últimos
4 bloques, ms; todos con timestamps detallados:
| Caso | Compose | Precompute | Base | p95 | p99 |
|---|---:|---:|---:|---:|---:|
| A1 | 5.53732 | .00013 | 5.52890 | 16.810 | 17.332 |
| B1 | 6.04840 | .46895 | 5.57687 | 17.535 | 18.276 |
| B2 | 6.02368 | .46438 | 5.55735 | 17.566 | 21.770 |
| A2 | 5.68352 | .00015 | 5.67647 | 17.308 | 18.107 |
A media 5.61042, B media 6.03604 (+7,59%). Sin mejora p95/p99.
360 cuadros validation, 1444 profile. 18 pruebas RVS, 104 backend
(1 ignorada), Clippy y Release correctos. Payload half 4147200 B, no
medición de residencia física. Evidencia No incluye/RVS-AO-20270101-115200.
Decisión: calidad/fallback comprobados en un cuadro, pero coste peor;
no activar por defecto. Siguiente: certificar bloque 2x2 en productor y
hacer una sola lectura en consumidor, evitando 1–4 guías por píxel.
## Segundo candidato: certificación 2x2 en productor
PLUSD_POST_AO_RVS_TILES=1 con RVS-AO. Cada tile evalúa ancla y todos
los píxeles existentes de su huella, sin salto de profundidad o normal.
Sólo conserva AO >=0,93. Estado +2 certificado, -2 rechazo; una lectura
en consumidor y fallback nativo si se rechaza. No extrapolar fuera.
SHA 2328D92C2D4B6AAD438EC19BF35F0F85058C2E28DF5257F8D0490350C4E9B30D.
Q/A/B 120 cuadros cada uno, 1080p M81, sin VUID/SYNC/Validation Error.
Q: verde 705580 (34,0268% total), rojo 345182, 67,1494% elegibles.
A/B todos: 99,7839% dentro de 2 RGB8, MAE .029699, max25.
Verdes: 99,3649% dentro de 2, MAE .087280, max25. Rojo y resto
100% idénticos (max0). Nuevamente prueba de fallback en cuadro fijo.
| Caso | Compose | Precompute | Base | p95 | p99 |
|---|---:|---:|---:|---:|---:|
| A1 | 5.45175 | .00015 | 5.45150 | 16.596 | 16.912 |
| B1 | 5.74475 | .40670 | 5.33788 | 16.906 | 17.485 |
| B2 | 5.87708 | .41480 | 5.46037 | 17.205 | 17.973 |
| A2 | 5.64347 | .00010 | 5.63265 | 17.385 | 18.688 |
Compose A 5.54761, B 5.810915 (+4,75%). Reduce la penalización
pero no demuestra ganancia neta. No activar. 19 RVS +104 backend,
Clippy y Release. 360 validation +1444 profile.
Evidencia No incluye/RVS-AO-TILES-20270101-115600.
Probar ancla de menor presupuesto únicamente para tile certificado; si
el coste/imagen no cumple, cerrar piloto experimental sin promoción.
## Tercer candidato: ancla compacta 3 muestras/banda
PLUSD_POST_AO_RVS_TILES_FAST=1 además de los dos flags anteriores.
Sólo el productor tile usa pesos anidados 3/12 (peso total 12), tabla
direccional y descarte de banda nula. Consumidores con rechazo siguen
AO original. RVS oráculo y reglas de tile sin cambios.
SHA 14DC73FA18E402C660F7DDB1F438C3D1E8317A7F4B5AC32A2E3E660EADE5056F.
Q/A/B 120 cuadros 1080p M81 por caso, sin VUID/SYNC/Validation Error.
Q 732208 verdes (35,3110% pantalla), 318554 rojos (69,6835% elegibles).
A/B todos 99,3414% dentro de 2 RGB8, MAE .062795, max27.
Verdes 98,1348% dentro de 2, MAE .177835, max27; rojo/resto exactos.
| Caso | Compose | Precompute | Base | p95 | p99 |
|---|---:|---:|---:|---:|---:|
| A1 | 5.57093 | .00015 | 5.56510 | 16.983 | 18.194 |
| B1 | 5.67658 | .14770 | 5.51923 | 17.199 | 18.390 |
| B2 | 5.62533 | .14513 | 5.47420 | 17.145 | 17.959 |
| A2 | 5.60522 | .00010 | 5.58862 | 17.051 | 17.766 |
A 5.588075, B 5.650955 (+1,13%); coste del productor reducido
~68,5%, pero la mejora neta de cuadro no existe y calidad peor.
19 RVS +104 backend, Clippy y Release. 360 validation +1444 profile.
Evidencia No incluye/RVS-AO-FAST-20270101-115900.
Decisión: cerrar RVS-AO 0.1 sin promoción a master. Los tres candidatos
quedan archivados, no ejecutar por defecto: el ahorro de evaluaciones
no equivale al ahorro del cuadro. Mantener fallback nativo y priorizar
la resolución interna/externa separada como siguiente unidad, sin
arrastrar el código experimental que no cumplió la meta.