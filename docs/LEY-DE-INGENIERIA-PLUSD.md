# Ley de ingeniería de PlusD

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

La oclusión ambiental usa una espiral rotada por píxel. El cuerpo animado conserva contacto cercano y queda fuera de las muestras lejanas y del rebote de superficies estáticas. El filtro puede introducir grano fino. La película de agua consulta la visibilidad del foco y estima la intersección del segmento hacia cada luminaria con un elipsoide sobre el actor. Es una aproximación de tronco para reflejos húmedos, sin intersección de triángulos ni aceleración RT. Los [rayos de software del visor](SOFTWARE-RT.md) tienen un alcance distinto.

Comparar series alternadas con idéntica escena y carga. Publicar p50, p95 y p99 de las muestras individuales cuando existan. Los temporizadores actuales agrupan 60 cuadros. De esos promedios por bloque no se deducen percentiles de cuadros ni latencia de mando. Para un perfil GPU consultar [QUALITY-BASELINE](QUALITY-BASELINE.md).

## 6. Condición de entrega

Conservar la revisión base y el listado de modificaciones locales. Anotar problema, hipótesis, artefacto previo, cambio, coste, prueba positiva, negativa y de recuperación, verificación visual, limitaciones y decisión. Toda alteración de layout, shader o sincronización requiere repetir el ciclo de ventana y el contraste en el dispositivo objetivo. Si se altera solo el taller, verificar que el motor aún funciona con el proyecto incluido.
