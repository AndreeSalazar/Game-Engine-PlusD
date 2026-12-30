# Ley de ingeniería de PlusD

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.

Aplicación al motor del tratado *Ley de Ingeniería Maestra* de Eddi Andreé Salazar Matos, edición de trabajo del 28 de diciembre de 2026. Referencia metodológica para el juego y sus herramientas. El motor se construye sin ese libro, sin SUPER GRAFO y sin proyectos privados. Las reglas del repositorio siguen en [AGENTS.md](../AGENTS.md).

## 1. La escena jugable decide qué medir

Una mejora se propone para una escena, un problema observable y un consumidor. Se declara de antemano qué debe mantenerse, qué coste se acepta y qué observación obliga a revisar la solución. Un archivo con menos de mil líneas aún puede tener demasiadas responsabilidades. La [organización](ORGANIZACION.md) asigna dueños y fronteras.

| Pregunta | Dueño y evidencia |
| --- | --- |
| ¿Se puede cargar el contenido antes de abrir una ventana? | El proyecto conserva manifiesto y datos. Project y Coast aplican las reglas de entrega. El lector común prepara incluso las capas distantes en modo de inspección. |
| ¿Cuánto cuesta construir el frente? | El encuentro mantiene la simulación y la geometría temporal. Se miden nanosegundos de generación CPU, bytes vivos y capacidad retenida. |
| ¿Dónde aparece una sombra duplicada? | El backend Vulkan separa visibilidad direccional, foco local, oclusión ambiental y composición. La cámara, el sector, la resolución y el cuadro de referencia se fijan antes de comparar. |
| ¿Se puede jugar de nuevo después de un fallo? | El proyecto opta por el guardado. Se valida un punto de control antes de restaurar, se ensaya una entrada inválida y se comprueba que la siguiente válida recupera la oleada. |
| ¿Quién decide publicar? | El autor. La inspección produce evidencia local y no instala el proyecto, ni inicia una partida, ni distribuye fuentes. |

## 2. Dos semáforos y un límite de confianza

El riesgo de cambio se conserva aunque pase una prueba. Rojo para sincronización, disposición de buffers, contratos de carga y datos persistentes. Amarillo para instrumentación, muestreo y criterios de decisión. Verde para cambios puros acotados con pruebas. Anotar además qué se pierde, el mecanismo de fallo y quién inicia el consumo.

La evidencia se clasifica por propiedad, revisión y entorno. Rojo ante fallo bloqueante. Amarillo para cobertura parcial. Verde solo tras ejecutar el criterio y conservar la prueba. HOST mide compilación, lógica y preparación de datos. GPU exige adaptador, driver, resolución, escena y captura reales. Un resultado de Vulkan no valida WGPU o DX12. Un mapa de dependencias no verifica la ejecución.

## 3. Entrada para artistas y herramientas

Desde PowerShell en la raíz, con el proyecto de ejemplo incluido o sustituyendo la carpeta por una ruta privada.

```powershell
$proyecto = 'projects/Zona Cero'
pwsh -File tools/plusd.ps1 -Offline -Backend ash -InspectProject -Project $proyecto
pwsh -File tools/profiling/plusd-host.ps1 -Project $proyecto -Repeat 3 -MaxLayerBytes 5000000
```

El primer comando mantiene los controles del lanzador. La última línea de salida del binario es JSON con esquema `plusd.host.v1`. Se usa el mismo cargador que al jugar, con el guardado desconectado. Cada capa se abre aunque esté fuera de los 64 m de entrada del streaming. La memoria temporal de cada capa se libera antes de la siguiente. Los archivos ASH se rechazan ante dimensiones incoherentes, vértices o UV no finitos e índices fuera de rango. También se comprueban los límites voxel, el contrato de atlas y las UV del material activo. No se comprueba contenido ajeno al sector inicial, ni se prueba la carga efectiva de cada recurso en el driver.

El segundo comando conserva el recibo en `No incluye/HOST/<ejecución>/report.json`. El umbral de cinco millones de bytes es un ejemplo, configurable y opcional. Se aplica a la suma de vértices, índices y UV de las capas estáticas ya preparadas. El atlas se informa aparte. La suma no equivale a la memoria residente ni a la VRAM, y excluye al actor, oleadas, copias internas y targets del renderer. Se verifica el presupuesto después de preparar los datos. Los límites por archivo siguen actuando durante la carga.

Si el sector incluye un frente, se simula una muestra de combate sin ventana. Tras 30 pasos de calentamiento se conservan 180 tiempos de generación de geometría, en orden, y percentiles de rango más próximo. Se excluyen la selección de objetivos, la física de los infectados, la subida Vulkan y la presentación. El reloj corresponde al trabajo completo de construir el lote. No se suman otra vez las llamadas interiores. La capacidad se retiene hasta liberar la escena. La tabla de índices solo crece cuando hay más caras y se entrega únicamente el prefijo vivo.

### Cómo demostrar un rechazo y la recuperación

1. Ejecutar la inspección sobre un proyecto conocido y registrar la carga en bytes.
2. Repetir con `-MaxLayerBytes 1` en el proyecto de ejemplo. Debe fallar con motivo de presupuesto y recibo rechazado.
3. Repetir con un umbral suficiente y las mismas fuentes. Conservar ambos recibos. El test de Rust `rejects_corrupt_distant_layer_and_recovers_without_upload` también prueba NaN, índice inválido y restauración.
4. Si cambió una entrada, reconstruir el recibo. Las huellas abarcan los archivos enumerados en el informe, el ejecutable, el manifiesto, el sector y sus capas. No son una certificación de toda la cadena de assets.

## 4. SUPER GRAFO e impacto

La cadena de revisión es fuente → contrato → consumidores → pruebas → artefactos → evidencia. El [grafo Vulkan](GRAFO-VULKAN.md) distingue la auditoría del repositorio, el plan de pases de GPU y la propuesta de tareas CPU. Para revisar las entradas de presentación se puede ejecutar `.\tools\profiling\plusd-grafo.ps1 -GrafoRoot '..\SUPER GRAFO'`. El análisis de admisión HOST se hace por separado.

```powershell
$grafo = '../SUPER GRAFO/ultra-carpetas/target/release/ultra-carpetas.exe'
pwsh -File tools/profiling/plusd-host.ps1 -Project $proyecto -Graph $grafo
```

La opción consulta `impacto` y `pruebas_afectadas` sobre los orígenes de la inspección, el frente y el volumen. Los JSON y errores de diagnóstico se guardan junto al recibo. Revisar los campos de recorte y referencias sin resolver. Los tests embebidos en módulos Rust pueden quedar fuera del índice. Los shaders incluidos por el compilador también exigen comprobar las entradas de build.rs.

| Fuente | Contrato | Consumidor | Prueba |
| --- | --- | --- | --- |
| coast/voxels.rs y coast/inspection.rs | Capa preparada con atributos e índices | Coast::stream y Project::inspect | Sector válido, capa distante corrupta y recuperación |
| outbreak/front.rs | Lote de cubos por paso | Mission::upload y Present | Aumento, reducción, vacío y regeneración sin índices sobrantes |
| terrain.vert y terrain.frag | Ancla del actor animado y superficie PBR | world-atlas.glsl | Ancla ausente, contacto de suelo, foco y reflejos |
| oclusion.glsl y rebote.glsl | Profundidad, normal y clase de material | compose.frag | Oclusión aislada y comparación de mapas reales |
| weather-field.glsl | Campo de cobertura y viento | atmosfera.glsl y lluvia.glsl | Misma cámara bajo lluvia, cielo despejado y cubiertas |

## 5. Diagnóstico gráfico y coste

Para reproducir una toma se fija `PLUSD_VK_FRAMES`, `PLUSD_VK_ENTRADA_FIJA=1`, `PLUSD_VK_VALIDATION=1` y una ruta PNG absoluta en `PLUSD_VK_CAPTURA_PNG`. Ejecutar `tools/plusd.ps1 -Offline -Run -Backend ash -Project <carpeta>`. En ejecuciones independientes, seleccionar `PLUSD_SHADOW_STAGE` entre `ambient`, `no-ambient`, `directional`, `local-direct`, `local-shadow` y `precompose`. Omitir esa variable en composición normal. Usar un proceso limpio para el ciclo de ventana.

La oclusión ambiental usa una espiral rotada por píxel. El cuerpo animado conserva contacto cercano y queda fuera de las muestras lejanas y del rebote de superficies estáticas. El filtro puede introducir grano fino. El reflejo analítico de lámparas estima el tronco del actor con un elipsoide. En el perfil de [luz de mundo por software](LUZ-DE-MUNDO.md), el suelo húmedo también consulta triángulos opacos de la capa estática. El personaje animado queda fuera de ese BVH. Los [rayos del visor](SOFTWARE-RT.md) tienen un presupuesto distinto.

Comparar series alternadas con idéntica escena y carga. Publicar p50, p95 y p99 de las muestras individuales cuando existan. Los temporizadores actuales agrupan 60 cuadros. De esos promedios por bloque no se deducen percentiles de cuadros ni latencia de mando. Para un perfil GPU consultar [QUALITY-BASELINE](QUALITY-BASELINE.md).

## 6. Condición de entrega

Conservar la revisión base y el listado de modificaciones locales. Anotar problema, hipótesis, artefacto previo, cambio, coste, prueba positiva, negativa y de recuperación, verificación visual, limitaciones y decisión. Toda alteración de layout, shader o sincronización requiere repetir el ciclo de ventana y el contraste en el dispositivo objetivo. Si se altera solo el taller, verificar que el motor aún funciona con el proyecto incluido.

## 7. Aplicación de FUERO al motor

| Principio | Decisión exigible en PlusD |
|---|---|
| L0, metro, dato y guardián | Definir un umbral y una condición de rechazo. A 60 Hz registrar los intervalos que pasan de 16,67 ms junto con p95, p99 y máximo. |
| L1 y L2, procedencia | Distinguir medición local, límite publicado del adaptador e hipótesis. Guardar revisión, controlador, resolución física, recorrido y calentamiento. |
| L3, sacrificio | Registrar memoria, latencia, energía o detalle visual que se intercambia por rendimiento. Si un coste se desconoce, dejarlo pendiente. |
| L4, probar el rechazo | Ensayar una dependencia circular, una escena inválida o una resolución recortada y confirmar que el control rechaza el resultado incorrecto. |
| L5, contratos | Consultar capacidades del adaptador y formatos de la superficie. Mantener una ruta raster si se rechazan los rayos de mundo. |
| L6a–c, responsabilidad | Separar decisiones de juego, datos de escena, grabación Vulkan y análisis. Abrir otro crate cuando exista un consumidor que lo justifique. |
| L6d, identidad | Para un traslado conservar rutas, pruebas y huellas. Si cambia el código comparar el resultado que debía permanecer invariante, incluida la imagen con reloj fijo. |
| L6e–g, riesgo | Separar el riesgo de cambiar una valla del estado de las pruebas. El cambio sigue siendo crítico aunque la ventana pase una vez. |
| L6h, consumo | Medir CPU, esperas y GPU sin sumar trabajo solapado. El tiempo de preparación puede incluir una espera de la valla del cuadro anterior. |
| L6i–j, rechazo y errores | Distinguir un recurso ausente, una capacidad no disponible y un fallo de validación. Un perfil que cayó a raster no acredita el coste de software. |
| L7 a L8b, propiedad | Identificar creador, lector final, condición de retirada y responsable de recuperación para cada recurso. |

## 8. Propuesta L9 para PlusD · Presupuesto perceptual

Extensión experimental para el motor, pendiente de adopción como ley. Cada trabajo gráfico debe justificar el coste por una contribución visible, funcional o necesaria para un cuadro posterior. Un efecto fuera de cámara puede seguir siendo necesario si produce una sombra, un reflejo o un dato de simulación.

El primer caso es el reflejo planar. En la imagen normal puede aportar información del agua. En la vista de impactos del BVH el shader termina antes de leer esa textura. La prueba de aceptación combina omisión de la pasada, comparación de la captura y conservación del reflejo en el modo jugable. Para una mejora que altere la imagen deliberadamente se fijan antes de probar las tolerancias, los recortes de referencia y los defectos que obligan a revertirla.

Madurez por alcance. La ruta ash tiene un orden de pases y medición por intervalo. La resolución adaptable, la reconstrucción a resolución parcial y la distribución general de tareas se mantienen en laboratorio hasta superar los [criterios de salida](CADENCIA-VULKAN.md). Las herramientas de IA deben conservar el motivo de las decisiones y la evidencia de lo que sigue pendiente.


## 9. L10 de PlusD — Ley del beneficio medido
**Dirección y decisión:** Eddi Andreé Salazar Matos, 29 de diciembre de 2026. Registrada como aplicación al motor de su Ley de Ingeniería Maestra.

**La elegancia de un algoritmo no demuestra su beneficio. Sólo se acepta una optimización cuando reduce un coste que limita el objetivo real, preserva los contratos requeridos y supera un examen reproducible.**

1. El trabajo reducido debe pertenecer al camino crítico: ahorrar draw calls, bytes, tiempos CPU o lecturas estáticas no implica automáticamente FPS. Medir con los componentes que realmente ejecutarán el mundo.
2. Identificar el coste trasladado: preparación adelantada, más memoria temporal, divergencia, esperas, trabajo de driver o mayor coste GPU. El solapamiento no es una suma de tiempos.
3. Antes de actuar, fijar escena, resolución, calidad, perfil, reloj/entrada, adaptador, versión, tolerancia visual y reglas de estabilidad. Mantener una ruta control.
4. Medir primero variación A/A. Luego A/B alternado, sin trazas ni capturas en examen de rendimiento. Si la dispersión excede la supuesta mejora, no hay evidencia suficiente. Si el criterio falla, el candidato queda apagado por defecto o se revierte.
5. Validar calidad y seguridad por separado: C02, temporalidad, contratos de memoria, sincronización y C06-U/C06-S/C07-L según el alcance. Una coincidencia de rangos o un grafo correcto no certifica la imagen ni el tiempo de GPU.
6. Registrar experimentos negativos con motivo, datos, revisión y próxima hipótesis. No repetir variantes del mismo supuesto sin evidencia nueva.

**Examen que originó esta ley:** [CPU-SHADOW-PREP 0.1](CPU-SHADOW-PREP-01.md), revisión lab 8e9b503. Adelantar rangos de sombras antes del fence mantuvo 900 cotejos exactos, pero S17 pasó 107,61→107,37 FPS y Encuentro 68,515→67,28 FPS en el piloto A/B/B/A; no se demostró ganancia. Además falló la repetibilidad visual incluso en A/A. Se conserva la hipótesis aislada y apagada por defecto. El siguiente objetivo es el coste dominante de composición GPU medido en el laboratorio, sin degradación oculta.

## 10. L11 de PlusD - Ley del reflejo directo (A -> C)
**Dirección e idea:** Eddi Andreé Salazar Matos, 29 de diciembre de 2026.
Propuesta de ley derivada de Linterna Vectorial y de la Ley de Ingeniería Maestra.
Implementación parcial en laboratorio; no equivale a una técnica de reflejos ópticos.

**Si un productor ya construyó un recurso válido para un consumidor, no se vuelve
a construir ni copiar por costumbre. Se conserva su identidad y se autoriza
al consumidor a consultar el original mientras sea íntegro y esté disponible.**

### Jerarquía de autoridad
| Nivel | Autoridad | Obligación |
|---|---|---|
| R0 | Productor A | Declara identidad, formato, versión, alcance, escritura y resultado. |
| R1 | Contrato de recurso | Verifica compatibilidad de uso, layout, permisos Vulkan, residencia, intervalo de vida y presupuesto. |
| R2 | Consumidor C | Lee el recurso original por una referencia válida; nunca muta el original sin contrato. |
| R3 | Coordinación | Barreras, vallas y dependencia de lectura/escritura; publica cambios sólo tras envío válido. |
| R4 | Guardián | Si falta evidencia de validez, conserva o recupera la ruta anterior. |
| R5 | Examen | Mide copias, bytes, costes, tiempo de pases, FPS, temporalidad e imagen; no deduce FPS de un contador. |

### Reglas
1. Antes A -> B -> C (generar, copiar, consultar); después A -> C (generar, consultar).
   B sólo desaparece si se prueba que no modifica información necesaria. La copia
   sigue justificada cuando cambia formato, dominio de memoria, propiedad,
   resolución, representación o cuando el original debe ser sobrescrito antes
   de terminar un lector. No prohibir copias universalmente.
2. Las referencias no sustituyen sincronización. Identificar el último escritor,
   todos los lectores y el primer uso incompatible. Evitar lectura concurrente
   con escritura no autorizada, memoria retirada, layout incompatible y alias
   de recursos en vuelo. No publicar por el mero hecho de grabar comandos.
3. Una identidad de recurso puede alternar roles sin duplicar contenido:
   dos imágenes existentes de historial mantienen generaciones distintas.
   Los descriptores compatibles consultan el par correcto; compartir un pipeline
   cuando se conserva su contrato. Nunca confundir compartir estado con
   compartir almacenamiento físico o con una caché de luz.
4. Invalida sólo la dependencia afectada. Cambios de cámara, resolución, formato,
   material, geometría y escena obligan a comprobar qué consumidores pierden
   validez. Restaurar sin utilizar historia obsoleta ni omitir información.
5. Medir coste neto, incluido el estado adicional del driver, la preparación
   CPU y sincronización. Menos bytes no demuestra menos tiempo de GPU ni más FPS.
   Mantener control original y ruta de respaldo; promoción según L10.
6. La ley puede extenderse a materiales, geometría, luces, datos de simulación
   y streaming únicamente al demostrar contratos equivalentes; no aplicar
   por analogía a todo el motor sin auditar productores y consumidores.

**Evidencia de origen:** LV-HISTORY-ALIAS-01 (ea2f7d9): 240 copias de HDR/geometría
omitidas en 120 cuadros a 1080p, sin nuevas imágenes. En S17 y combate el pase
History pasa de 0,133/0,235 ms respectivamente a prácticamente cero en el
piloto; FPS global casi igual. LV-HISTORY-SHARED-02 (fe29ebf) comparte
pipeline, 230 pruebas y cuatro comparaciones 1080p locales. El riesgo de
sincronización sigue siendo alto; C03 y C06 globales pendientes.

## 11. L12 de PlusD - Ley de la soberanía del tiempo
**Dirección e idea:** Eddi Andreé Salazar Matos, 29 de diciembre de 2026.
Propuesta para C03 y para la futura orquestación del mundo.

**La identidad temporal de un cuadro nace del estado que lo produce, no de
la velocidad del hardware que lo ejecuta. No se comparan dos cuadros como
si fueran iguales sin certificar su tiempo y sus entradas.**

### Jerarquía de relojes
| Reloj | Dueño | Función |
|---|---|---|
| T0 | Simulación | Tick del mundo, física, IA, eventos, estado narrativo. |
| T1 | Render | Muestra de tiempo coherente con T0, interpolación, animación y efectos. |
| T2 | Presentación | Cadencia real de adquisición, entrega/monitor y latencia. No gobierna T0. |
| T3 | Medición | Cronómetro monotónico host y timestamps GPU; observan el coste, no alteran el contenido. |
| T4 | Reproducción QA | Secuencia explícita de cuadros, eventos, semillas y estados. Reloj fijo por cuadro para el examen, no para la partida normal. |

### Reglas
1. En QA, un cuadro n a frecuencia f tiene tiempo t(n)=t0+n/f.
   No depende de tiempo de compilación, FPS, espera de valla, capturas,
   lectura de diagnóstico, carga del equipo o velocidad de GPU. Fijar
   también el reloj de animación, lluvia, partículas, luces y estado de
   física cuando participen. El reloj del juego normal no se congela.
2. Registrar identidad del cuadro y generación de recursos: cámara, pose,
   estado, semilla, resolución, tiempo, flags de historial y todas las
   dependencias que influyan. La identidad exacta es un contrato verificable,
   no una comparación aproximada de una sola cámara.
3. Un intento fallido o recreación de swapchain no avanza el examen por sí
   mismo. Reintentar el mismo cuadro con el mismo snapshot; publicar historia
   sólo al completar la operación que autoriza el siguiente consumidor.
   La simulación no se ejecuta dos veces por reintento de una presentación.
4. Control A/A antes de A/B; repetir B/B, alternar orden y comparar
   los mismos cuadros. Si el control no cumple su tolerancia, el banco
   permanece amarillo: investigar el origen, no ampliar tolerancias para
   conseguir verde ni culpar al candidato sin evidencia.
5. Para C03: verificar historia válida/invalidada ante giro, teletransporte,
   corte, cambio de lente, resize, retirar/restaurar geometría, eventos
   dinámicos y primera muestra. Nunca reutilizar historia incompatible.
   Registrar diferencia visual, mensajes Vulkan y recuperación.
6. Examinar rendimiento aparte de la certificación visual. Tiempo de
   simulación, tiempo del cuadro y tiempo de ejecución no son equivalentes.
   UNCAPPED mide capacidad real; el reloj fijo de QA no fuerza FPS
   ni elimina trabajo gráfico del examen de rendimiento.
7. Solo declarar verde la propiedad demostrada. La validez del reloj en
   una escena sintética no acredita toda una campaña, todas las GPU ni
   el comportamiento bajo streaming extremo.

### Aplicación inmediata pendiente
El banco LV-LIFECYCLE-QA bloquea entrada pero el render, fuera de replay,
consulta elapsed_seconds() del pipeline. La sesión también puede utilizar
Instant::now(). Los controles 1/1 y 2/2 del hito fe29ebf mostraron
diferencias, incluida variación RGB de hasta 3/255. Esta es una causa
plausible identificada en código; falta confirmar si explica toda variación.
Separar un reloj QA explícito del reloj normal, usar tiempo por cuadro y
estado de escena determinista, mantener el movimiento de cámara del ensayo.
Repetir controles A/A, B/B y A/B de 108 cuadros en el fixture, conservar
18 PNG por ensayo y los contratos de GPU. No bajar el umbral C02
(99% RGB exacto y max 2/255); investigar cualquier resto.
Continuar sólo tras terminar el otro trabajo en el equipo.
C03 global sigue amarillo. No hay compilación o GPU nueva por esta propuesta.
