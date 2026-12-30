# LV-HISTORY-SHARED-02 - acceso directo con pipeline compartido

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
29 diciembre 2026. Candidato experimental. Master intacto.
PLUSD_HISTORY_ALIAS=1 conserva control de dos Pipeline; =2 mantiene
un Pipeline de composicion y, si hay particulas, un Pipeline de particulas,
cada uno con dos PaletteSet compatibles. No duplica shaders/pipelines.
Los descriptores alternos conservan su propio pool/layout/sampler, creados
con las mismas definiciones de bindings; la alternancia modifica solo
el propietario seleccionado tras queue_submit2 correcto. No crea imagenes,
no altera shaders; la creacion perezosa del humo prepara ambas vistas.
Radiance experimental mantiene fallback de copias. Modo default sin alias.

## Resultados locales
RTX3060, 1080p, 120 cuadros por modo, sincronizacion validada:
| Banco modo1 vs modo2 | RGB exacto | diferencia maxima | pixeles >2 |
|---|---:|---:|---:|
| S17 |100%|0|0|
| Smoke |100%|0|0|
| Static |99.927951%|1|0|
| Multi |99.222512%|2|0|

Sin VUID/errores de validacion en 8 ejecuciones; 240 copias omitidas
por cada corrida. C02 local 4/4. No medir FPS con captura/validacion.
No prometer ahorro de memoria privada del driver: no se ha medido.
C03 ciclo dinamico a 720p, 108 cuadros, 18 comparaciones por par:
1/2 minimo 98.338759%, max3, 5 puntos bajo99%, dos pixeles >2;
1/R1 (control mismo modo) minimo98.043186%, max3, 12 bajo99%, tres >2;
2/R2 minimo99.115343%, max3, cero bajo99%, dos >2;
R1/R2 minimo98.822591%, max3, 9 bajo99%, uno >2.
Sin VUID registrados. Discrepancias tambien presentes en control,
por ello no atribuirlas solo al candidato ni aprobar C03. Corregir
determinismo de escena y repetir. C06 global pendiente; no hay
benchmark de tiempo de inicio o FPS para este cambio.
67 backend + 163 bin = 230 pruebas aprobadas, 1 ignorada preexistente,
Clippy -D warnings del backend/bin y check sin preview aprobados.
Evidencia privada LV-HISTORY-SHARED-02, comparisons.json y lifecycle-controls.json.
Proximo: determinismo temporal, then medir cuellos dominantes de composicion
y visibilidad de luces locales. No promover.
