# GPU · Pista VULKAN

La ruta prioritaria de ejecución usa ash. Consulta el [grafo de siete pases](../../docs/GRAFO-VULKAN.md), la [distribución de módulos](../../docs/ORGANIZACION.md) y el [protocolo de medición](../../docs/CADENCIA-VULKAN.md). Las herramientas externas de análisis son opcionales.

Pista objetivo. La base técnica está cerrada y el crate ya presenta: instancia
segura, mensajería de validación, dispositivo físico elegido por capacidades,
dispositivo lógico con cola de gráficos, superficie Win32, swapchain, comandos y
sincronización. B03b dibuja el valle con la malla de `plusd-terrain` y la cámara de `plusd-scene`. Windows está verificado. Linux tiene una ruta Xlib pendiente de prueba en un escritorio Linux.

La descomposición en categorías, el árbol de shaders y las dos formas de organizar
los crates están en [ARQUITECTURA.md](ARQUITECTURA.md). El contrato de descriptores
de cada carpeta de shaders vive en `GPU/VULKAN/plusd-vulkan/shaders/`.

## Entrada de ejecución actual

La app nativa vive en src/bin/plusd-vulkan.rs. Sus módulos de escena y HOST PORT están en src/vulkan/coast/ y src/vulkan/gpu_batch/. El renderer y sus recursos Vulkan siguen bajo GPU/VULKAN/plusd-vulkan/. Cargo requiere la feature vulkan-preview para este target. tools/plusd.ps1 invoca este binario con ash por defecto; el sandbox WGPU es otro target.

La tabla B02–B07 de esta guía conserva los cortes de la base Vulkan. El estado de los pases de Costa y del personaje se detalla en [ESTADO_COSTA.md](../../projects/Costa%20PlusD/ESTADO_COSTA.md).

## Qué debe entregar

Una ruta de presentación y dibujo que hable Vulkan directamente, con control
explícito de:

- Instancia, capas de validación y extensiones requeridas y opcionales.
- Dispositivo físico elegido por capacidades reales, no por nombre.
- Colas, swapchain, adquisición y presentación con su política de reciclado.
- Asignación de memoria por tipo y por uso, con bytes lógicos publicados.
- Barreras, layouts y sincronización por semáforos de línea de tiempo.
- Render passes o *dynamic rendering*, decidido con una medida, no por moda.
- Shaders SPIR-V con su reflexión de descriptores.

## Qué consume

- `plusd-window`: handle estándar `raw-window-handle 0.6.2` y tamaño físico.
- `plusd-scene`: vista de cámara en coordenadas de mundo.
- `plusd-terrain`, `plusd-assets`, `plusd-animation`: geometría y poses ya resueltas.
- `src/project.rs`: escena, sol, atmósfera y presupuestos.
- La descripción de cuadro definida en `GPU/README.md`. Nada de simulación.

## Decisiones cerradas

| # | Decisión | Elegido | Coste aceptado |
| --- | --- | --- | --- |
| 1 | Base de la API | `ash 0.38.0`, la misma versión que ya resuelve wgpu | Control total con `unsafe` explícito en cada llamada. |
| 2 | Excepción de `unsafe` | `GPU/VULKAN/plusd-vulkan` declara `[lints.rust] unsafe_code = "allow"` y expone una API segura | Cargo no permite heredar `workspace = true` y sobrescribir; este paquete no hereda lints nuevos del workspace. |
| 3 | Ubicación | `GPU/VULKAN/plusd-vulkan`, con el binario `vulkan-probe` | La verificación previa solo acepta paquetes dentro del workspace; El código y el contrato de Vulkan se encuentran bajo `GPU/VULKAN/`. |

La organización en crates también está cerrada: un solo crate con módulos por
categoría (decisión 10 de [ARQUITECTURA.md](ARQUITECTURA.md)).

## Decisiones abiertas

| # | Decisión | Opciones | Criterio |
| --- | --- | --- | --- |
| 4 | Alcance del primer cuadro | color sólido, después triángulo, después terreno | Un cuadro sólido valida swapchain, sincronización y presentación antes de tocar geometría. |
| 5 | Validación | capas de validación activas por variable de entorno | Un fallo de validación es rojo, no una advertencia. |

## Orden de cortes

| Corte | Qué hace | Prueba de salida |
| --- | --- | --- |
| B00 | Estructura, contrato y carril. | Enlaces revisados; el motor compila igual. |
| B01 | Cierra las decisiones 1–3, crea el crate, la instancia segura, la validación y el dispositivo lógico; sin swapchain. | `tools/plusd.ps1 -Offline` verde, sin dependencias cruzadas y sonda con RTX 3060. |
| B02 | 🟢 Swapchain win32 con `oldSwapchain`, comandos, sincronización y cuadro de color sólido, sin wgpu. | Presentar en RTX 3060 con validación activa y ciclo abrir → resize → minimizar/restaurar → cerrar sin fugas. |
| B03a | Primer pipeline nativo con GLSL/SPIR-V, viewport y scissor dinámicos. | Lanzar con validación activa y presentar 90 cuadros. |
| B03b | Buffers de vértices e índices, profundidad D32 y cámara recorrible. | 90 cuadros y ciclo de ventana en Windows. |
| B04 | Memoria por tipo, barreras y tiempos por pase propios. | Publicar método, muestras y p50/p95. |
| B05 | Materiales, sombras y agua. | Paridad visual con la pista WGPU y presupuesto declarado. |

## Riesgos conocidos

- **`unsafe`.** Resuelto en B01: un solo crate con la excepción declarada. La
  revisión sigue siendo manual, bloque a bloque, y cualquier `unsafe` nuevo fuera
  de `GPU/VULKAN/plusd-vulkan` rompe la compilación.
- **Presentación en Windows.** Resuelto en B02 con `VK_KHR_win32_surface`: abrir,
  resize, minimizar/restaurar y cerrar presentan con validación limpia.
- **Dos rutas que divergen.** Si la pista WGPU sigue recibiendo efectos y la Vulkan
  no, la comparación deja de ser válida. Cada efecto nuevo se decide una vez y se
  implementa en la pista que corresponda, o se documenta la diferencia.
- **Contenido.** Los shaders WGSL no se reutilizan: hay que producir SPIR-V. Se
  puede compilar WGSL a SPIR-V con `naga` como puente temporal, pero eso vuelve a
  introducir una dependencia de wgpu y debe declararse como tal.
- **Presupuesto.** La pista Vulkan no sustituye la raster jugable hasta que B05
  pase la comparación; hasta entonces el juego sigue en WGPU.

## Estado

🟢 B02: Vulkan presenta por sí mismo un cuadro de color sólido en la RTX 3060,
sin wgpu de por medio.

| Comprobación | Resultado |
| --- | --- |
| `tools/plusd.ps1 -Offline` | 🟢 exit 0 con formato, Clippy `-D warnings`, fronteras y 65 pruebas (5 de selección de swapchain). |
| `vulkan-probe` | 🟢 RTX 3060: cargador 1.4.341, dispositivo discreto, `Context` con cola 0. |
| `cargo run --no-default-features --features vulkan-preview --bin plusd-vulkan` | 🟢 1280 × 720, `B8G8R8A8_SRGB`, 90 cuadros presentados con `PLUSD_VK_FRAMES=90`. |
| Misma prueba con `PLUSD_VK_VALIDATION=1` | 🟢 exit 0, cero mensajes de validación y cero objetos filtrados al destruir. |
| Ciclo de ventana con `PLUSD_VK_VALIDATION=1` | 🟢 1280 × 720 → 884 × 461 → 1084 × 611 → minimizar (0 × 0, dibujo suspendido) → restaurar 1084 × 611 → cerrar. Exit 0, cero mensajes de validación. |
| `tools/plusd.ps1 -Run -Backend vulkan-native` | Valle nativo. El juego por Vulkan se selecciona con `-Backend wgpu-vulkan`. |

La sonda y la demo crean `Context` (instancia + dispositivo + cola), la segunda
además superficie, swapchain, pool y semáforos. `Present::draw` adquiere, graba
un *dynamic rendering* con `CLEAR`, envía y presenta. Los semáforos de
presentación son uno por imagen, porque reutilizar uno solo entre imágenes es un
error de validación (`VUID-vkQueueSubmit-pSignalSemaphores-00067`).

**Fallo corregido en la prueba de resize.** Crear una segunda swapchain sobre la
misma superficie sin retirar la anterior devuelve `ERROR_NATIVE_WINDOW_IN_USE_KHR`.
`Swapchain::create` recibe ahora la swapchain vieja en `oldSwapchain` y la nueva la
retira; la anterior solo se destruye después de que la creación tenga éxito. La
prueba automática de resize lo detectó antes de dar B02 por cerrado.

El visor usa los shaders de [scene/](plusd-vulkan/shaders/scene/README.md). Los vértices e índices viven en memoria visible al host y coherente. La profundidad D32 usa memoria local del dispositivo. La cámara se entrega en 64 bytes de push constants. Staging hacia VRAM y el [kernel nativo](plusd-vulkan/shaders/compute/README.md) quedan para terreno paginado.

## Cómo se prueba

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend vulkan-native
cargo run -p plusd-vulkan --bin vulkan-probe
cargo run --no-default-features --features vulkan-preview --bin plusd-vulkan
$env:PLUSD_VK_VALIDATION='1'
$env:PLUSD_VK_FRAMES='90'
.\tools\plusd.ps1 -Offline -Run -Backend vulkan-native
# Ciclo de ventana automático (usa la API Win32 sobre el proceso ya compilado):
cargo build --no-default-features --features vulkan-preview --bin plusd-vulkan
powershell -NoProfile -ExecutionPolicy Bypass -File tools\validation\window\vulkan_resize_test.ps1
```

El visor requiere `glslc` y `spirv-val` del Vulkan SDK, a través de `VULKAN_SDK` o en `PATH`. Cargo solo los usa al habilitar `vulkan-preview`. El ejecutable nativo se construye con `--no-default-features`.

La sonda sale con 0 si hay al menos un dispositivo y con 1 si falta el cargador,
falla Vulkan o no hay dispositivos. La demo cierra la ventana a mano o, con
`PLUSD_VK_FRAMES`, tras presentar ese número de cuadros; sale con 0 si el
contexto, la swapchain y la presentación funcionaron. `tools/validation/window/vulkan_resize_test.ps1`
redimensiona, minimiza, restaura y cierra la ventana; falla si el proceso sale con
error o si la validación emite un mensaje.

### Recorrer el valle

En Windows, `tools/plusd.ps1 -Offline -Run -Backend vulkan-native -Seed 8941` abre el valle. Usa **WASD** para moverte y las **flechas** para mirar. Con el binario recién compilado por el lanzador, `tools/validation/window/vulkan_resize_test.ps1 -TerrainSeed 8941` prueba el redimensionado del terreno y su profundidad.

En Linux se requiere sesión X11, driver Vulkan 1.4 para el perfil predeterminado, Rust y las herramientas de shaders en PATH o en VULKAN_SDK. La ruta queda pendiente de prueba gráfica.

```bash
cargo run --locked --no-default-features --features vulkan-preview --bin plusd-vulkan -- 8941
```

El argumento es la semilla. El ejemplo con la feature y sin semilla abre el triángulo de diagnóstico.

## Contrato de cuadro nativo

La ruta `-Backend ash` arranca con el perfil Vulkan 1.4 por defecto.
Los shaders se compilan con `glslc` y se validan con `spirv-val` para el perfil seleccionado. La prueba de escritorio usó el
dispositivo Vulkan 1.4.341 de la RTX 3060. El lanzador ejecuta Clippy
del visor nativo y las pruebas de `plusd-vulkan` para este selector.
El grafo de dependencias del visor contiene `ash` y se compila con
`--no-default-features --features vulkan-preview`.

| Paso | Entradas | Salida y consumidor |
| --- | --- | --- |
| Cascadas | Cámara, sol y mallas | Dos mapas de profundidad que lee la composición. |
| Escena | Mallas, materiales, reloj actual y reloj anterior | HDR lineal, normales y profundidad en vista, y desplazamientos previos de vegetación y personaje. |
| Composición | Destinos de escena, cascadas e historial anterior | Color de salida de la swapchain. |
| Historial y presentación | HDR y geometría del cuadro actual, imagen compuesta | Copias persistentes para el cuadro siguiente y presentación. |

Los datos de movimiento están en un destino `RGBA16F`, con XYZ en el
espacio de vista actual. El canal W indica si el desplazamiento de una superficie animada es válido.
La composición suma el desplazamiento antes de proyectar en la cámara
anterior. El cuerpo, la ropa y el cabello evalúan la pose anterior. Las cintas de
pelo también usan la vista anterior para reconstruir su orientación.
Los cambios de tamaño reconstruyen los destinos.

La adquisición y la presentación encadenan semáforos con `vkQueueSubmit2`.
Las transiciones de swapchain, HDR, geometría, movimiento e historial usan
`vkCmdPipelineBarrier2`. La transición de adquisición comparte la etapa
`COLOR_ATTACHMENT_OUTPUT` con la espera del semáforo.

El contrato de Vulkan exige que las imágenes estén en su layout antes
de usarlas como adjuntos de dynamic rendering. PlusD realiza las
transiciones fuera de los pases. Véase la
[especificación de dynamic rendering de Khronos](https://docs.vulkan.org/features/latest/features/proposals/VK_KHR_dynamic_rendering.html).

## Prueba de movimiento en Costa

```powershell
$env:PLUSD_VK_VALIDATION = '1'
$env:PLUSD_COMPARAR_PASEO = '1'
$env:PLUSD_CICLO_LUZ = '1'
$env:PLUSD_HISTORIAL_ESTATICO = '1'
$env:PLUSD_GPU_TIMINGS = '1'
$env:PLUSD_VK_FRAMES = '120'
.\tools\plusd.ps1 -Offline -Run -Backend ash -Sector 'projects/Costa PlusD/Assets/Paseo.scene.json'
```

Para inspeccionar el nuevo destino, repite con
`$env:PLUSD_VK_MOSTRAR_MOVIMIENTO = '1'`. Los canales muestran la
magnitud del desplazamiento XYZ amplificada para diagnóstico.
Al volver al modo color, usa `$env:PLUSD_VK_MOSTRAR_MOVIMIENTO = $null`.

Ambas vistas del Paseo presentaron 120 cuadros. El cuadro inicial del
diagnóstico quedó negro, y el cuadro 56 presentó 13 115 píxeles con
desplazamiento visible. La pasada de color registró medias GPU de
8,32 ms en sombras, 4,40 ms en escena y 0,78 ms en composición e
historial sobre 60 cuadros. También pasó el ciclo de cambio de tamaño,
minimización, restauración y cierre con la semilla 8941, sin mensajes
de validación. Las capturas quedan en `No incluye/Recorrido ash movimiento/`. Después de
migrar la sincronización, la repetición de 180 cuadros y el ciclo de ventana
pasaron con `VK_VALIDATION_VALIDATE_SYNC=true` y cero errores registrados.

## Niebla de altura en Costa

La bruma costera integra la densidad en el trayecto visual. La capa
es más densa cerca de la cota de agua y pierde densidad con la altura.
La lluvia aumenta el espesor y el sol bajo aporta un tinte cálido
en su dirección. Las escenas sin un plano de agua conservan su
bruma anterior por distancia.

En el reflejo planar se evalúa el trayecto entre la superficie
reflejada y el plano de agua. El tramo del agua a la cámara se añade
al componer la vista principal. El cielo de respaldo usa el mismo
modelo al reflejarse. La composición separa la luz dispersada en el
aire de las contribuciones de sol y ambiente antes de aplicar
sombras u oclusión.

Pulsa **F6** hasta **Transmitancia de niebla** o arranca con
`PLUSD_VK_MOSTRAR_NIEBLA=1`. En la RTX 3060 pasaron diez pruebas y
180 cuadros de Paseo con validación de sincronización. La composición
e historial midieron 0.95–0.96 ms de GPU a 1280 × 720. El valle seco
con semilla 8941 completó el ciclo de ventana sin errores.

## Atmósfera de Costa

El cielo integra densidad y dispersión aproximadas en una capa entre
480 y 1050 metros. La vista principal y la cámara planar usan
14 muestras por rayo. Si el agua recurre directamente al cielo, usa
cuatro muestras del mismo campo. El viento mueve la densidad en
coordenadas de mundo. Dos muestras en la dirección del sol estiman la
atenuación de la luz en la escena y se filtra el detalle cuando las
muestras del rayo quedan muy separadas cerca del horizonte.

Activa `PLUSD_CICLO_LUZ=1` para cambiar clima con **F7** y hora con
**F8**. En RTX 3060 a 1280 × 720 se presentaron 180 cuadros con
validación de sincronización y se comprobaron los pasos de sunny
16:00 a clear 16:00 y clear 18:00. La etapa de escena, incluido el
reflejo planar, midió 8.42–8.50 ms de GPU en las ventanas de 60
cuadros del recorrido soleado.

## Reflejo planar y luz bajo el muelle

Para una superficie de agua a una sola altura, Vulkan dibuja una cámara
espejada a media resolución por eje. Descarta las superficies bajo el
agua mediante profundidad conservadora y reutiliza las mallas y
materiales de Costa. La composición mezcla el reflejo planar con los
impactos del trazado en pantalla según su confianza. La transmisión,
la espuma y los brillos solares se componen por separado.

La madera del muelle recibe un relleno difuso verdiazul aproximado de la
superficie del agua. Depende de la orientación y distancia al agua, y
se suma al canal ambiental. El pase planar refleja el sombreado de escena
antes de las sombras y la oclusión de la composición principal.

Con `PLUSD_VK_SIN_REFLEJO_PLANAR=1` se puede comparar con el trazado en
pantalla. Para comprobar el cambio de tamaño con el pase activo:

```powershell
$env:VK_VALIDATION_VALIDATE_SYNC = 'true'
.\tools\validation\window\vulkan_resize_test.ps1 -Sector 'projects/Costa PlusD/Assets/Paseo.scene.json'
```

RTX 3060, 1280 × 720. Pasaron diez pruebas, el ciclo de ventana en
Paseo y 180 cuadros sin errores de validación. La etapa de escena,
incluyendo el reflejo planar, midió 8.09–8.24 ms de GPU en las
ventanas de 60 cuadros del recorrido.

## Reflejos del agua en pantalla

El agua usa RGB del destino de iluminación para guardar su reflejo de
cielo y A para guardar el peso de Fresnel tras espuma y niebla. La
composición recorre el segmento reflejado en píxeles e interpola la
profundidad recíproca. Comprueba espesor, orientación y distancia al rayo
antes de reemplazar una parte del reflejo de cielo. La transición cerca
del borde de la pantalla y el límite de distancia preservan el cielo
cuando faltan datos de escena. El recorrido está limitado a 48 pasos.

La vista **Confianza de reflejos** está en **F6** o se puede abrir con
`PLUSD_VK_MOSTRAR_REFLEJOS=1`. Cerca del muelle se verificaron los
reflejos de los pilotes en RTX 3060. El recorrido de Paseo presentó
180 cuadros sin errores con validación de sincronización. Composición
e historial midieron 0.87–0.88 ms de GPU en las ventanas de 60 cuadros
de esa prueba a 1280 × 720.

El trazado en pantalla solo refleja geometría visible desde la cámara
principal. La cámara espejada del pase planar cubre parte de lo que
queda fuera de esa vista. La interpolación proyectada se basa en el
planteamiento descrito por
[McGuire y Mara](https://jcgt.org/published/0003/04/04/).

## Sondas de irradiancia en Costa

Paseo declara seis sondas en `irradiance_probes`. Cada entrada tiene
posición local, radio, dirección de procedencia, intensidad y tinte
RGB lineal. Vulkan conserva las sondas en una sección fija del
uniforme de escena. La vista principal y el reflejo planar evalúan
su aporte según posición en el mundo y orientación de la superficie.

Las posiciones se ajustan a mano. Si una sonda omite `tint`, Costa
estima su color al cargar el sector con cuatro muestras de superficie.
Distingue terreno, agua y plataformas y usa la pendiente para estimar
la proporción de roca. Paseo calcula tres tintes de esta forma y
conserva tres ajustes manuales. El color sigue la iluminación de la hora.

Las cajas opacas de `irradiance_occluders` contienen dos esquinas XYZ
en metros locales. El shader descarta las sondas cuyo segmento hasta
el receptor atraviesa una caja. Paseo contiene tres cajas. Para
comparar, `PLUSD_VK_SIN_BLOQUEADORES_SONDAS=1` omite solo las cajas.

En la toma controlada bajo el muelle, una sonda situada encima de la
plataforma dejó de iluminar los soportes y la cara inferior. La
comparación se hizo con el rebote de pantalla desactivado. En la
RTX 3060, Paseo presentó 180 cuadros y completó el ciclo de ventana
sin mensajes de validación. La etapa de escena con reflejo planar
midió 9.26–9.33 ms de GPU a 1280 × 720.

**F6** ofrece **Sondas de irradiancia**. Para arrancar directamente
en esa vista, usa `PLUSD_VK_MOSTRAR_SONDAS=1`. El control
`PLUSD_VK_SIN_SONDAS=1` desactiva las sondas. Con el rebote de
pantalla desactivado, la toma a ras del agua comprobó una sonda
detrás de la cámara, con contribución visible en la madera.

En RTX 3060 pasaron las pruebas nativas, 180 cuadros de Paseo,
el ciclo de ventana y un arranque del valle sin sondas. La escena
con reflejo planar midió 9.30–9.41 ms de GPU a 1280 × 720 en las
ventanas de 60 cuadros del recorrido.

## Rebote difuso en Costa

La composición aproxima un rebote entre superficies visibles con
16 muestras en dos radios en metros. La geometría y las normales
permiten descartar pares mal orientados. Una muestra intermedia
de profundidad estima si hay un bloqueador. El color del emisor se
ajusta con su sombra solar y con una aproximación de la respuesta
difusa de la superficie receptora. El agua contribuye menos y se
reduce la parte especular almacenada en el destello y reflejo.

Las vistas **Rebote indirecto** y **Compuesto sin rebote** están en
**F6**. También se pueden seleccionar al iniciar con
`PLUSD_VK_MOSTRAR_REBOTE=1` o `PLUSD_VK_SIN_REBOTE=1`. El control
omite el rebote en pantalla y conserva el relleno local del muelle.
La vista aislada amplifica el efecto. El resultado depende de la
geometría visible y del radio de muestreo.

RTX 3060 a 1280 × 720. Se comprobaron tomas de Paseo con el rebote
activo, desactivado y aislado, y una toma a ras del agua. Pasaron
180 cuadros y el ciclo de ventana con validación Vulkan. Composición
e historial midieron 0.99–1.00 ms de GPU en ventanas de 60 cuadros.

## Oclusión ambiental y difusión de piel

El pase de escena escribe un destino `RGBA16F` adicional. RGB conserva
la luz ambiental y A guarda la intensidad especular de la piel. La
composición aplica oclusión a RGB y sombras a la contribución solar.
Conserva la niebla y usa el canal A para excluir los brillos especulares
del filtro de difusión de piel. El destino cuesta unos 7 MiB de datos
de imagen a 1280 × 720 y se recrea al cambiar el tamaño de ventana.

La oclusión usa 24 muestras en dos radios de espacio de vista sobre la
profundidad visible. Se inspira en Scalable Ambient Obscurance y aún
consulta la profundidad a resolución completa. La difusión estima dos
distancias de dispersión y rechaza muestras de otros materiales o
superficies separadas mediante sus normales y profundidad.

Pulsa **F6** en Paseo para alternar entre el compuesto, las vistas de
material, la piel sin difusión y la oclusión ambiental. Para abrir
directamente la vista de AO, define `PLUSD_VK_MOSTRAR_AO=1`. El control
de piel `PLUSD_PIEL_SIN_DIFUSION=1` también desactiva el ajuste del
terminador solar de piel.

En la RTX 3060 con Vulkan 1.4.341 pasaron las 10 pruebas y se
presentaron 180 cuadros de Paseo con validación de sincronización.
La composición e historial midieron 0.81–0.84 ms de GPU por cuadro,
promediados en ventanas de 60 cuadros. El valle con semilla 8941
pasó la comprobación de ventana con cero mensajes de validación.

## Cobertura del cabello y de la vegetación

La cobertura temporal del detalle fino viene activa por defecto.
La composición estima cobertura en los bordes del cabello y del
follaje con vecinos de profundidad compatible. Usa movimiento, normal,
material y profundidad para validar el cuadro anterior. Reduce su
influencia si la deformación es rápida o el borde solo cubre una parte
del píxel. Las superficies que quedan expuestas se reconstruyen con
la información del cuadro actual.

En Paseo, la comparación de los cuadros 100–112 del recorrido a
1280 × 720 midió una diferencia media de luminancia entre cuadros de
4.198 a 3.960 en el recorte de cabello y de 0.274 a 0.269 en el recorte
de palmeras. Esta métrica local también incluye movimiento real. En
la RTX 3060 se presentaron 180 cuadros con validación de sincronización.
La composición con historial midió 0.98–1.01 ms de GPU. El ciclo de
ventana del sector pasó sin mensajes de validación.

## Palmeras de Costa

`palms` contiene hasta 24 colocaciones `[x, z, alto, radio]` en
metros locales. Paseo usa seis mallas procedurales ajustadas al suelo.
Cada una tiene tronco curvo con corteza anillada y doce frondas con
folíolos de geometría. Las frondas se deforman con el viento según su
flexibilidad, y comparten el movimiento entre la vista principal,
los mapas de sombra y el reflejo planar.

Paseo generó 12 744 triángulos de palmera. En la RTX 3060 se
presentaron 180 cuadros a 1280 × 720 con validación de sincronización
y se comprobó el ciclo de ventana del sector. La escena con reflejo
planar midió 9.08–9.22 ms de GPU en las ventanas de 60 cuadros.

## Suelo y hierba de Costa

El shader de suelo combina hierba, tierra y piedra por pendiente y
manchas en metros. El mapa mineral reutilizado se mezcla a dos escalas y
sus pendientes se proyectan sobre la superficie antes de añadir
microrrelieve. La humedad oscurece el albedo y reduce la rugosidad.

`grass_patches` es un conjunto opcional de rectángulos en metros
locales. Se generan hojas deterministas ancladas en la malla del
terreno, con menos densidad hacia los bordes. Se excluyen las zonas
sumergidas, los obstáculos y las superficies transitables elevadas.
La malla se carga como una capa Vulkan junto a las demás de la escena.
El vértice de hoja se dobla desde la raíz y comparte iluminación,
sombras y reproyección con el material de vegetación.

Paseo generó 25 932 triángulos de hierba. En RTX 3060 se presentaron
180 cuadros con validación de sincronización. La escena, con reflejo
planar, midió 9.01–9.09 ms de GPU a 1280 × 720 en las ventanas de
60 cuadros. El valle con semilla 8941 pasó el ciclo de ventana.

## Vegetación y sombras de contacto en Costa

El material de hojas recibe la posición, la normal y el tinte de vértice.
Separa la luz reflejada del lado iluminado de la que atraviesa el lado
en contraluz. La selección de hojas en el ASH1 actual usa el tinte verde
del vértice porque la capa de vegetación comparte un ID con la corteza.

La cascada cercana estima la distancia entre el bloqueador y el receptor
a partir de la profundidad. Su filtro aumenta la penumbra cuando ambos
se separan. La cascada lejana usa el radio fijo. El shader de composición
consume ambas sin cambiar los destinos de Vulkan. La idea de ajustar el
filtro según la separación se describe en las
[notas de Percentage-Closer Soft Shadows](https://developer.download.nvidia.com/shaderlibrary/docs/shadow_PCSS.pdf).

Prueba con el recorrido de Costa de la sección anterior. En RTX 3060 a
1280 × 720 se presentaron 180 cuadros con validación de sincronización
activa. La composición con historial tardó 0.75–0.76 ms de GPU de media
en las ventanas de 60 cuadros del recorrido. El ciclo de ventana del valle
con semilla 8941 pasó con cero mensajes de validación.

## Perfil de shaders Vulkan 1.4

Para comprobar el perfil predeterminado Vulkan 1.4 en Costa:

```powershell
Remove-Item Env:PLUSD_VK_SHADER_TARGET -ErrorAction SilentlyContinue
$env:PLUSD_VK_VALIDATION = '1'
$env:VK_VALIDATION_VALIDATE_SYNC = 'true'
$env:PLUSD_COMPARAR_PASEO = '1'
$env:PLUSD_CICLO_LUZ = '1'
$env:PLUSD_HISTORIAL_ESTATICO = '1'
$env:PLUSD_VK_FRAMES = '180'
.\tools\plusd.ps1 -Offline -Run -Backend ash -Sector 'projects/Costa PlusD/Assets/Paseo.scene.json'
```

El cargador y el adaptador deben admitir la versión del perfil. Para
compilar y ejecutar con 1.3, establece `PLUSD_VK_SHADER_TARGET` en
`vulkan1.3`. Retira la variable para volver al perfil 1.4. Las pruebas usaron el SDK 1.4.350.0 y un
cargador y dispositivo Vulkan 1.4.341 en la RTX 3060.

La escena envía por un uniform de 48 bytes la transformación, los
tiempos de pose y el ojo de la cámara anterior. El shader evalúa las
dos poses con las mismas influencias óseas y escribe las diferencias
en el destino de movimiento. El cabello usa una mezcla temporal más
conservadora que las superficies opacas. La vista de diagnóstico
acepta `PLUSD_VK_MOSTRAR_MOVIMIENTO=actor` para todo el personaje y
`PLUSD_VK_MOSTRAR_MOVIMIENTO=hair` para el cabello. En la captura
Vulkan 1.4, el cuadro cero quedó negro y el 56 mostró 1791 píxeles
con desplazamiento en el cabello. La captura verifica los vectores;
queda pendiente medir la reducción de parpadeo con una referencia
de mayor muestreo.
