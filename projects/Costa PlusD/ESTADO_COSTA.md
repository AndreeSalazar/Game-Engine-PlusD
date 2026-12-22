# Estado del recorrido de costa en PlusD

Entrada nativa: `tools/launchers/costa/Costa.cmd` abre la muestra de agua y boyas. `tools/launchers/costa/Mandy.cmd` abre el atuendo 0 de cs_mandy en un punto de exhibición de Costa12. Las flechas orbitan alrededor del personaje y W/S cambian la distancia. tools/launchers/costa/Leonida.cmd abre el relieve general PAMH con Mandy. WASD desplaza al personaje sobre los triángulos del terreno y las flechas orbitan la cámara. Los tres visores usan Vulkan mediante ash.

| Grupo | Dueño o código reutilizable | Estado en el visor nativo y prueba pendiente |
| --- | --- | --- |
| 1. Terreno y fondo | plusd-terrain, src/vulkan/coast | Recorte PAMH y superficie de agua dibujados. Validar continuidad del relieve entre recortes al desplazarse. |
| 2. Objetos y colocaciones | HOST, src/vulkan/coast, plusd-vulkan | Dos boyas situadas por coordenadas de mapa. Faltan casa, muelle, árboles y edificios del recorrido, con colisiones donde sean accesibles. |
| 3. Materiales | plusd-assets, plusd-vulkan | Mandy en Costa usa ASH2 con UV y atlas por pixel para color, normales, rugosidad y metal. Las mallas anteriores conservan ASH1. Validar piel, pelo, hojas y cristal en movimiento. |
| 4. Luz y atmósfera | plusd-vulkan, plusd-shadow | Sol, cielo procedural y atenuación por nubes. El visor ash proyecta sombras direccionales con dos mapas D32 de 1024 × 1024 y añade sombras de contacto en pantalla. |
| 5. Agua y reflejos | plusd-vulkan | Ondas, espuma, reflejo del cielo y trazado en pantalla contra la profundidad de la escena. Se reutiliza el color HDR anterior para impactos compatibles con cámara y luz estables. La simulación dinámica de aguas someras y la refracción de geometría quedan pendientes. |
| 6. Lancha | HOST, plusd-assets, plusd-vulkan | Identificar un casco navegable, importar sus materiales y comprobar asientos, motores, volante y escala. La boya es un objeto de navegación estático. |
| 7. Personajes y animación | plusd-assets, plusd-animation, src/vulkan/coast | Mandy reproduce la marcha con deformación por huesos en ash; el pelo sigue la cabeza con oscilación de puntas. El HOST conserva también el clip de reposo. Faltan transiciones jugables, expresiones, Jason y un segundo NPC. |
| 8. Interacción y navegación | plusd-game, plusd-scene | Control del actor sobre el relieve disponible en Leonida. Pendientes peldaños, puerta, embarque, flotación, colisión y estela. Criterio: completar porche, muelle y giro en lancha con ocupantes anclados. |
| 9. Cámara | plusd-scene, plusd-window, src/bin/plusd-vulkan | Vista libre y órbita alrededor del actor con acercamiento. Falta seguimiento de un actor móvil y evitar obstáculos. |
| 10. Sectores | src/atlas/world_stream.rs, plusd-visibility, Kernel-GPU | Hay índices de colocaciones y otras rutas de terreno en el motor. El visor ash abre un sector fijo. Probar carga, descarga y reutilización de recursos al cruzar una celda. |
| 11. Imagen final | plusd-vulkan, GLSL de escena | Hay bruma y filtrado de ondas. Medir coste por pase y revisar aliasing, exposición, sombras y parpadeo con un recorrido reproducible. |
| 12. Secuencia jugable | plusd-audio, plusd-ui, plusd-game | Conectar sonido ambiente y pasos, objetivos, diálogo, subtítulos y minimapa con el recorrido. Verificar sincronía durante el paseo y el embarque. |

## Prueba de cierre

Jason sale de la casa, llega al muelle y pasa junto a los NPC. La cámara conserva contacto visual en los escalones y la baranda. Desde la costa se ven edificios, vegetación y sus reflejos. Para la extensión en lancha, comprobar embarque, estela en un giro y cruce de sector. Registrar vídeo, tiempos de cuadro, memoria y errores de validación. La presentación de la muestra de Mandy valida carga, dibujo y cámara de inspección; la prueba de cierre sigue pendiente.

## Composición global en Vulkan

RenderCosta.cmd abre la costa con los efectos globales. F7 cambia el clima, F8 avanza la hora, F9 alterna el mapeo tonal y F10 compara la composición con la imagen base bajo la misma cámara y luz.

El visor genera primero dos mapas de sombra ortográficos con semiextensiones de 24 y 128 m alrededor de la cámara. A continuación dibuja iluminación en RGBA16F y guarda normales en espacio de vista y profundidad lineal en otra imagen RGBA16F. El pase de pantalla aplica visibilidad solar, sombras cortas y oclusión ambiental con ocho muestras. Para el agua busca intersecciones en pantalla y mezcla el reflejo con la superficie según Fresnel. Para píxeles de piel aplica difusión local limitada por material, profundidad y normal. El mapeo tonal se ejecuta al final.

Estas implementaciones son de PlusD. La reflexión local documenta los programas y sus conexiones. La reproducción de las operaciones originales y su validación contra capturas del juego siguen pendientes. La presentación usa una swapchain sRGB. El HDR es interno.
## Material mineral del terreno y precipitación

El shader global de terreno combina sus capas procedurales con una muestra de color del almacén data/ttdb/terrain/ttdb_terrain_0_7.ttpf, hash 0091d785042edd00. Se seleccionó por su aspecto mineral. Su ubicación original en el mapa no está identificada. Los recursos suelo-color.rgba y suelo-superficie.rgba contienen diez niveles de 512 × 512 a 1 × 1 en RGBA8. El primero usa sRGB. El segundo guarda normales y rugosidad lineales derivadas del contraste de la muestra. El sampler repite en coordenadas de mundo y filtra entre niveles.

RenderCosta.cmd permite recorrer los climas con F7. Los módulos locales W_MOD_precip_0, W_MOD_precip_60 y W_MOD_precip_100 determinan las clases de intensidad. PlusD ajusta su respuesta especular, oscurece el terreno expuesto y genera ondas de impacto en el agua. La cobertura original por sector, los mapas de superficie de autor y la simulación de acumulación y drenaje siguen pendientes.

## Paseo de Costa12

PaseoCosta.cmd abre una escena de diseño de PlusD sobre el relieve de Costa12. Las colocaciones de la vivienda, calle, muelle, palmeras y hierba son locales a esta demostración. El generador reproducible es preparar_paseo.py del HOST. Desde la puerta, W conduce por el porche, la calle y la acera al último tablón. La colisión limita los cambios de altura a 32 cm por paso y bloquea agua de más de 45 cm de profundidad. Las flechas orbitan. F7 cambia clima, F8 hora, F9 mapeo tonal y F10 composición.

Las cuatro mallas estáticas se cargan a menos de 64 m de sus límites y se liberan por encima de 80 m. La malla del personaje permanece residente. La madera, el pavimento y la vegetación tienen respuestas de material propias. Los reflejos de superficies estáticas visibles se reproyectan al fotograma anterior y descartan muestras incompatibles por profundidad y material. La composición estima un rebote corto desde píxeles vecinos y el shader del agua aproxima el fondo refractado según la profundidad.

PLUSD_GPU_TIMINGS activa consultas de timestamp en colas compatibles. Cada 60 cuadros se reportan medias de sombras, escena y composición con historial. Las cifras varían con la cámara, resolución y equipo. El recorrido todavía requiere captura de referencia del juego para evaluar fidelidad; los reflejos fuera de pantalla, la GI de escena completa, las estelas de lancha, los vectores de movimiento de personajes y la IK de pies siguen pendientes.
### Cabello y comparación temporal del Paseo

El shader de vértices usa la pose actual y una muestra anterior del hueso de cabeza de Mandy. El retardo aumenta de raíz a punta hasta 75 ms, con un desplazamiento máximo de 2,8 cm. El GLB local declara 23.583 hebras de cabello y 924 de cejas, todas de ocho puntos. La deformación secundaria se aplica únicamente al cabello. Esta aproximación carece de autocolisión y colisión contra los hombros.

El recorrido de comparación usa pasos de 1/60 s, marcha, frenado y giro de cámara. Para repetirlo, establecer PLUSD_COMPARAR_PASEO=1, PLUSD_CICLO_LUZ=1 y PLUSD_VK_FRAMES=120 y ejecutar tools/plusd.ps1 -Offline -Run -Backend ash -Sector "projects/Costa PlusD/Assets/Paseo.scene.json". Una segunda ejecución con PLUSD_HISTORIAL_ESTATICO=1 activa el historial experimental de superficies estáticas. El lanzador interactivo habitual usa el reloj real.

Prueba en RTX 3060, 1280 × 720. Las dos ejecuciones presentaron 120 cuadros. Con la capa de captura Vulkan se compararon los cuadros 40 a 47. El cambio absoluto medio RGB entre cuadros consecutivos en escala 0–255 fue 7,0656 sin filtrado y 7,0652 con filtrado. La diferencia absoluta media entre pares alineados fue 0,0346. La comparación incluye el movimiento de cámara y personaje. Para atribuir una mejora al antialiasing queda medir el error con una referencia sobremuestreada y regiones de bordes.
### Relieve de superficies y referencia 1440p

La madera y las superficies duras usan altura procedural filtrada por huella de píxel, microoclusión de cavidades y reflejo dieléctrico con rugosidad variable. La lluvia modifica el albedo y la rugosidad según la inclinación. El shader consume posiciones, normales y color de las mallas existentes. El relieve afecta la iluminación por píxel.

En los ocho cuadros del recorrido a 720p, el error RGB medio sobre píxeles con gradiente de luminancia mayor que 12 fue 9,340 sin historial estático y 9,371 con historial estático. La referencia fue el mismo recorrido a 2560 × 1440 con PLUSD_REFERENCIA_2X=1, reducida con Lanczos. Esta medición precede al cambio de materiales. El modo de menor error queda por defecto.

Prueba de salida en RTX 3060 con tools/plusd.ps1 -Offline -Run -Backend ash -Sector "projects/Costa PlusD/Assets/Paseo.scene.json". Los controles pasaron y se presentaron 120 cuadros a 1280 × 720. Media de 60 cuadros de GPU de 5,91 ms en sombras, 3,21 ms en escena y 0,63 ms en composición e historial.
### Material del muelle

El Paseo asigna el perfil 11 a la malla del muelle en Paseo.scene.json. El perfil consume posición, normal y tinte ASH1. El módulo materials/muelle.glsl proyecta los mapas en coordenadas del mundo y entrega iluminación HDR. El color se lee en sRGB y la otra textura es lineal, con pendientes de normales en RG, oclusión en B y rugosidad en A. Ambos mapas originales son de 512 × 512 con diez niveles y se generan con preparar_material_muelle.py del HOST. El cargador Vulkan reutiliza los descriptores de texturas del terreno y la clasificación de superficies opacas en composición incluye el perfil 11.

En la RTX 3060 pasaron los controles de tools/plusd.ps1 -Offline -Run -Backend ash -Sector "projects/Costa PlusD/Assets/Paseo.scene.json", la prueba de caminar hasta el extremo y 120 cuadros a 1280 × 720. Se inspeccionó una captura de Mandy caminando sobre el muelle a las 16:00. Queda pendiente una captura equivalente con lluvia.
### Agua costera en Vulkan

El módulo shaders/water/costa.glsl recibe la posición, la profundidad aproximada del fondo, el clima y la luz del Paseo. Entrega color HDR y normales para la composición de reflejos. Filtra las ondulaciones por huella de píxel, ilumina el lecho con cáusticas aproximadas y usa contornos de profundidad para el oleaje de espuma. La malla del agua sigue plana.

Pasaron los controles de tools/plusd.ps1 -Offline -Run -Backend ash -Sector "projects/Costa PlusD/Assets/Paseo.scene.json" y se presentaron 120 cuadros a 1280 × 720 en RTX 3060. Medias GPU de 60 cuadros: sombras 5,93 ms, escena 3,21 ms, composición e historial 0,63 ms. Se revisó una captura desde el muelle con sol a las 16:00.
### Cobertura de las hebras

El módulo ribbons.rs deriva el centro, la tangente y el semiancho de cada pareja de vértices de las hebras animadas. terrain.vert orienta el ancho a la cámara y usa la dirección de la luz durante el pase de sombras. El archivo de escena y las mallas conservan sus formatos. El búfer de vértices de Vulkan pasa de 40 a 56 bytes por vértice.

Pasaron los controles de tools/plusd.ps1 y se presentaron 120 cuadros a 1280 × 720 en RTX 3060. El pase de sombras promedió 8,14 ms, la escena 4,44 ms y la composición 0,72 ms. El primer plano lateral aún muestra puntos en el contorno y cuero cabelludo entre las raíces. Quedan por resolver la cobertura subpíxel, la densidad de la base y la colisión con los hombros.
### Resolución de bordes del cabello

La reflexión auditada registra HairStrandGBuffer en smh_draw_2, pases con máscara en hair_resolve y programas de cómputo de estado y velocidad en smh_sim_0. Los identificadores documentan las etapas declaradas. Su semántica exacta y el orden de ejecución necesitan evidencia adicional.

La composición Vulkan de PlusD incorpora un filtro espacial propio de un píxel. Usa la etiqueta de material y la profundidad para limitar la contribución de las hebras sobre el fondo. El Paseo pasó los controles y presentó 120 cuadros a 720p en RTX 3060. En una repetición del primer plano lateral cambiaron 7.327 píxeles RGB. Queda pendiente medir estabilidad temporal en movimiento y resolver la densidad de las raíces.
### Reflexión local y difusión de piel

El índice del catálogo registra las etapas y tipos de recursos de los 932 efectos. El volcado íntegro vive en No incluye/Reflexion-render como JSON comprimido. Se comprobó que el contenido descomprimido reproduce el SHA-256 de la relectura del HOST.

El efecto subsurfacescatter declara dos técnicas y 16 pases. PlusD filtra su imagen HDR de piel en radios de 6 y 18 mm, ponderados por canal. El tipo de material, la profundidad y las normales limitan la difusión. El módulo suma la corrección a la iluminación ya compuesta.

Pasaron los controles de tools/plusd.ps1 y se presentaron 120 cuadros a 720p en RTX 3060. La composición promedió 0,78 ms durante 60 cuadros.
Se capturó el cuadro 64 del mismo primer plano en dos ejecuciones de 74 cuadros a 720p. PLUSD_PIEL_SIN_DIFUSION=1 inicia la vista de diagnóstico que omite tanto la difusión en composición como el sombreado envolvente de la piel. La comparación cambió 26.841 píxeles RGB y permite comprobar ambas contribuciones juntas.
### Máscara y profundidad del cabello

SixNG registró 18 técnicas de hair_resolve, incluidas variantes de filtrado con máscara, clasificación por mosaicos y resolución de profundidad. La relectura focalizada está en Exportados/Estudio/Render/Hair-Resolve.json del HOST. La referencia Leonida/Mandy se consultó en el commit 30a8510.

El módulo propio cobertura-fina.glsl consume el color HDR, la etiqueta de material y la profundidad de la escena. La composición añade muestras diagonales de bajo peso cuando detecta un borde por sus vecinos cardinales. Pasaron los controles de tools/plusd.ps1 y se presentaron 120 cuadros a 720p en RTX 3060. Queda pendiente medir la estabilidad en movimiento.
### Ancho de las raíces

ribbons.rs ensancha gradualmente los cuatro primeros pares de cada hebra animada con un máximo de 0,65 mm adicionales de semiancho. Los cuatro pares finales conservan su ancho de origen. Pasaron los controles de PlusD y se presentó el mismo recorrido de 74 cuadros en RTX 3060 antes y después. En el cuadro 64, el recorte de comparación cambió 7.839 píxeles. El cuero cabelludo sigue visible entre raíces. La captura verifica el ajuste espacial. Quedan pendientes la acumulación de cobertura y la prueba de estabilidad temporal.
### Separación de pases y presentación

El módulo present/passes.rs graba sombras, escena, composición y copia de historial. Recibe cámara, destino y estado del escenario de PlusD. Conserva las barreras que hacen legibles las cascadas y los destinos de escena antes de composición. El código de presentación controla la adquisición y entrega de la imagen a la ventana.

Pasaron los controles de tools/plusd.ps1 y el Paseo presentó 120 cuadros a 720p con validación Vulkan en RTX 3060. El crate también compiló sin preview. La repetición del primer plano lateral produjo un cuadro 64 idéntico byte por byte al de la referencia antes de la separación. Los tiempos de GPU medidos en 60 cuadros fueron 8,30 ms en sombras, 4,40 ms en escena y 0,79 ms en composición e historial.

## Recorrido de calidad visual

Cada corte se compara con cámara, exposición, resolución y contenido fijos.
Los módulos de la ruta nativa viven en `GPU/VULKAN/plusd-vulkan`.

| Corte | Prueba de salida |
| --- | --- |
| Historial de superficies estáticas | Comparar una toma quieta y el recorrido; comprobar rechazo en cortes de cámara y al revelar superficies. |
| Imagen temporal de objetos animados | Añadir vectores de movimiento de cámara y objetos; medir estelas y parpadeo en pelo, hojas y siluetas. |
| Materiales, cielo y sombras | Comparar madera, metal, roca y piel bajo el mismo sol y cielo; revisar sombras de contacto y transiciones entre cascadas. |
| Rebote e interiores | Medir luz en un interior con una abertura y comprobar el reflejo de un objeto que queda fuera de cámara. |
| Agua y atmósfera | Revisar absorción, refracción y espuma en la orilla; medir niebla y nubes en un paneo con luz fija. |
| Primeros planos | Ver piel, cabello, ojos y tela bajo iluminación frontal y contraluz en movimiento. |
| Recorrido a escala | Repetir el trayecto con streaming, registrar memoria y tiempos por pase y revisar cambios de LOD. |

### Historial con rechazo por superficie

```powershell
$env:PLUSD_COMPARAR_PASEO = '1'
$env:PLUSD_CICLO_LUZ = '1'
$env:PLUSD_VK_VALIDATION = '1'
$env:PLUSD_GPU_TIMINGS = '1'
$env:PLUSD_VK_FRAMES = '120'
$env:PLUSD_HISTORIAL_ESTATICO = '1'
.\tools\plusd.ps1 -Offline -Run -Backend ash -Sector 'projects/Costa PlusD/Assets/Paseo.scene.json'
```

Para la toma de control, usa el mismo comando con `$env:PLUSD_HISTORIAL_ESTATICO = $null`.
La reproyección filtra subpíxeles e ignora muestras que discrepan en la capa,
profundidad o normal. El color estático se limita al rango local del cuadro.
La reproyección se reinicia ante cortes de cámara, cambios de lente o de
iluminación y cuando el redimensionado reconstruye los destinos.
El cabello y las superficies animadas aún dependen del filtro espacial.

En la RTX 3060 a 1280 × 720, ambas tomas completaron 120 cuadros con validación
Vulkan. Se compararon siete capturas. El primer cuadro fue idéntico y en el 56
el historial modificó al menos tres niveles de 8 bits en 1449 píxeles. La media
de composición e historial, sobre la muestra de 60 cuadros registrada por el
visor, fue de 0,73 ms sin historial estático y 0,74 ms con él. Estas mediciones
verifican uso y coste del filtro. La reducción del parpadeo queda por medir
contra una referencia de mayor muestreo.

### R06a · Iluminación nocturna local Vulkan · 🟡

PlusD reserva ocho luces puntuales dentro del bloque `SceneProbeData` que ya
usa la escena, con validación de radio, color, lúmenes y tamaño; no agrega un
set ni descriptores Vulkan. El sidecar `Assets/Paseo.scene.lights.json` define
tres luces cálidas de prueba sobre el embarcadero. El mismo shader entrega
respuesta difusa/especular a Mandy, suelo, tablones y vegetación, y brillos a
la superficie y a sus reflejos.

`Ciclo-luz.json` conserva sus colores y añade compensación de exposición por
hora: +0,70 EV a las 21:00, con transiciones graduales desde el atardecer hasta
la madrugada. Es un valor fijo del perfil; el motor aún no calcula adaptación
automática desde un histograma de luminancia.

**Build, 4 de diciembre de 2026.** `cargo fmt --all -- --check` y `cargo build
--bin plusd-vulkan --no-default-features --features vulkan-preview`
terminaron con código 0. El build ejecutó `glslc` y `spirv-val` para los
shaders de escena, agua y pase planar. No se hizo una inspección visual del
resultado: Windows canceló el inicio de la ventana y no quedó un proceso del
visor abierto.

**Límites de este corte.** Las fuentes puntuales aún no tienen mallas de farol,
mapas de sombra locales, perfiles IES ni iluminación global física. La próxima
comprobación debe comparar 21:00 antes/después, mirar la madera y el rostro en
movimiento, y contrastar los brillos del agua desde varios ángulos.


### R06b · Materiales de personaje reutilizables · 🟡

Separé el contrato de materiales y luz de personaje de los IDs propios de Costa.
La biblioteca Vulkan contiene funciones para piel con envolvente y máscara SSS,
tela con fibras rasantes, córnea GGX y cabello anisotrópico sobre cintas. `terrain.frag`
solo adapta los tipos 3–6 y entrega radiancia de escena, visibilidad y luces puntuales.
El pase espacial de piel conserva 16 muestras, ahora con radios de 4/12 mm y
reconstrucción especular coherente con F0 dieléctrico 0,04.

**Build, 4 de diciembre de 2026.** `cargo fmt --all -- --check` y
`cargo build --offline --locked --bin plusd-vulkan --no-default-features
--features vulkan-preview` terminaron con código 0. El build compiló los shaders
con `glslc` y validó SPIR-V para Vulkan 1.4, incluido el pase planar.
La inspección de Mandy con cámara fija en frente/contraluz y modos F9/F10 queda
pendiente; no se comprobó la ventana visual en este corte.

**Límites.** Los presets no consumen todavía mapas de piel/roughness/normal/espesor
del asset, iris/córnea separados, ni geometría y guías de strands. El SSS es una
aproximación espacial a resolución de pantalla, no una difusión volumétrica.


### R06c · Mapas normales de Mandy · 🟡

El HOST ahora muestrea bilinealmente los mapas normales del GLB y los hornea en
las normales ASH1, generando tangentes en las primitivas que carecen de ellas.
Para esta extracción: 15/16 materiales referencian normal map, 42.496 vértices
recibieron muestras y cinco primitivas necesitaron tangentes generadas. También
se reconstruyeron 64 normales nulas de cintas casi verticales. La malla conserva
443.591 vértices, 400.366 triángulos, posiciones y orden de índices; el buffer de
animación sigue compatible.

**Validación de asset.** El conversor terminó y comprobó el tamaño binario ASH1
(20.773.680 bytes); posiciones e índices permanecen idénticos. El asset actualizado
no tiene normales nulas. `cargo fmt --all -- --check` y el build offline de
`plusd-vulkan` terminaron con código 0; el build quedó incremental porque el shader
no cambió en este corte. La inspección visual del asset actualizado queda pendiente.

**Límite.** El mapa se hornea por vértice. Sigue pendiente guardar UV/tangentes
en un formato de asset y muestrear normal, rugosidad y metal por píxel con mips.


### R06d - Material PBR por pixel de Mandy - 🟡

ASH2 conserva el orden de los 443.591 vertices y su tabla de indices de animacion, y anade UV y un selector de material por vertice. El conversor genera dos atlas 2048x2048, organizados en 4x4 tiles con seis mip levels y gutter repetido: color sRGB y superficie lineal (normal tangente XY, roughness B y metalness A). PlusD muestrea ambos en el fragment shader, reconstruye TBN con derivadas de posicion/UV y alimenta BRDF GGX, SSS de piel, tela, ojos y respuesta local.

La importacion final tiene 443.591 vertices, 400.494 triangulos, un ASH2 de 26.098.308 bytes y dos sidecars de 22.364.160 bytes cada uno. Se preservan los UV repetidos originales y se usan gradientes explicitos al envolverlos en el atlas. Catorce de los quince normal maps se aplican por pixel; el material de las manos usa UV1 para el albedo y UV0 para sus mapas de superficie, asi que conserva albedo y usa normal/roughness neutros para evitar desalinearlos. El pelo conserva las cintas animadas y no muestrea este atlas.

`cargo fmt --all -- --check` y `cargo build --offline --locked --bin plusd-vulkan --no-default-features --features vulkan-preview` terminaron con codigo 0. La inspeccion visual de la nueva ruta queda pendiente; el shader compila, pero eso no valida aun su apariencia. El arranque de `tools/launchers/costa/MandyEstudio.cmd` cargo 112 poses/966 huesos y 400.494 triangulos; RTX 3060, Vulkan 1.4.341, 1280x720 y swapchain sRGB. El proceso termino con codigo 0, pero la captura visual no se obtuvo porque el controlador UI fallo; aspecto visual pendiente. alphaMask usa corte fijo 0.5; la transparencia BLEND real, mapas de espesor/oclusion/emision y shading anisotropico por hebra siguen pendientes.

Para abrir la escena de Mandy:

```powershell
Set-Location 'C:\Users\Salazar\Documents\Game Engine PlusD'
.\tools\launchers\costa\MandyEstudio.cmd
```

### R06e · Relleno ambiental nocturno por elevación solar · 🟡

El perfil nocturno eleva suavemente el mínimo de ambiente del cielo hasta 0,22 cuando el sol está bajo el horizonte y mezcla ese relleno durante el crepúsculo. El dato viaja en el mismo skyAmbient que consumen los materiales, la niebla y el compositor, así que no aparece una corrección de exposición distinta entre pases. El sol, la exposición EV y las luces locales conservan sus controles.

Pendiente: inspección visual a las 21:00 y en el crepúsculo con cielo despejado y nublado; ajustar el nivel si lava negros o aplana contraste.

### R06f · Datos de groom por hebra en ASH2 · 🟡

El exportador preserva UV, clump y variant del groom SixNG en los tres campos auxiliares de cada vértice de hebra. El selector negativo codifica clump y variant; el shader usa esa clave estable para variación pequeña de tono, rugosidad y anisotropía por grupo. La geometría, el orden y los índices del asset importado permanecen iguales.

Verificación de datos: 443.591 vértices y 400.494 triángulos; posiciones, colores e índices idénticos a la versión anterior; 989 claves clump/variant distintas y UV de groom finitos. Pendiente la inspección visual a varias distancias y movimiento para calibrar el grano.

### R06g · Cobertura de borde para cabello subpíxel · 🟡

El compositor da un peso de cobertura mayor a los bordes del cabello que a las hojas y a la geometría fina general. Usa los vecinos de profundidad compatible y mantiene el historial temporal existente; el ajuste busca reducir el punteado de las cintas subpíxel sin cambiar su geometría.

Pendiente de inspección visual: comparar el close-up y la marcha a 720p, revisar halos, y medir el resultado también a 1080p. Esto suaviza los bordes; no sustituye transparencia ordenada ni MSAA.


## Perfil reproducible P0 — primera captura

`tools/profiling/plusd-profile.ps1` compila ash offline y mide 600 cuadros útiles, además de 60 cuadros para drenar timestamps. Captura sol a las 16:00 y noche a las 21:00 a 1280 × 720, con replay determinista y validación Vulkan. Evidencia completa en `No incluye/Perfiles Vulkan/20261205-205334Z/`; datos del primer intento con incidencias en `No incluye/Perfiles Vulkan/20261205-205040Z/`.

| Luz | CPU del proceso | Pico de memoria | Sombras | Escena | Composición/historial | Total de pases medidos |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Soleado, 16:00 | 1.875 ms | 279,43 MiB | 10,95 ms | 12,10 ms | 1,15 ms | 24,21 ms |
| Soleado, 21:00 | 2.062,5 ms | 279,38 MiB | 10,78 ms | 11,96 ms | 1,18 ms | 23,92 ms |

Ambas pasadas completaron 660 cuadros, guardaron diez ventanas GPU de 60 cuadros y reportaron cero mensajes de validación. En el primer intento, la capa detectó que el shader pide `DemoteToHelperInvocation` y que el dispositivo no habilitaba esa feature; `plusd-vulkan` ahora verifica soporte Vulkan 1.3 y la habilita antes de crear el dispositivo. El primer perfil también cerraba antes de vaciar el último bloque GPU; el perfilador añade los 60 cuadros de drenaje.

Estos tiempos son medias de los tres pases instrumentados, no el coste completo de cuadro ni una cifra de FPS. La revisión visual manual con capturas equivalentes de día/noche y movimiento/reposo, junto con el registro de defectos, sigue pendiente; P0 permanece amarillo.


## Corrección AO de Mandy · artefacto visual

La captura nocturna enviada mostró moteado sobre piel y ropa con la variante de 16 muestras y giro hash por píxel. Aunque compilaba y pasaba la validación API, esa variante se revirtió. El shader activo conserva el kernel anterior de 12 muestras en espiral dorada fija y aplica el AO por material: 0,55 tela, 0,35 piel, 0,25 ojos y 0,08 cabello. Los pesos del actor son provisionales hasta tener mapas AO por material.

Perfil de la versión corregida: `No incluye/Perfiles Vulkan/20261205-211617Z/`; 660 cuadros, diez ventanas GPU por luz y cero mensajes de validación.

| Luz | Sombras | Escena | Composición/historial | Suma de pases |
| --- | ---: | ---: | ---: | ---: |
| Día, 16:00 | 10,644 ms | 11,259 ms | 0,659 ms | 22,562 ms |
| Noche, 21:00 | 11,222 ms | 12,340 ms | 1,170 ms | 24,732 ms |

La prueba rotada anterior (`20261205-210444Z`) se conserva como evidencia del fallo: composición 1,334 ms día y 1,361 ms noche, pero el patrón de píxel producía granulado y quedó descartado. La captura visual tras el arreglo aún no se ha revisado. El tinte naranja restante viene de los focos del muelle (`[1.0, 0.43, 0.18]`) y del relleno de noche; calibrar el balance luz cálida/luz de cielo es el siguiente corte, separado del AO.
