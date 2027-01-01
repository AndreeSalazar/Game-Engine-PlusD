# PlusD Animation — Director y taller

## Principio

Un solo evaluador, **plusd-animation**, independiente del sistema operativo, de
Vulkan y de las reglas de un juego. Blender es el autor de recursos, no un
requisito durante el juego. El host decide el estado semántico y la velocidad;
el Director resuelve fases, transiciones, máscaras, jerarquía y pose. La cámara,
colisiones, física, entrada, audio y reglas de juego siguen en sus carriles.

Referencia conceptual: [Animation Blueprints](https://dev.epicgames.com/documentation/en-us/unreal-engine/animation-blueprints-in-unreal-engine),
[Blend Spaces](https://dev.epicgames.com/documentation/en-us/unreal-engine/locomotion-based-blending-in-unreal-engine),
[Sync Groups](https://dev.epicgames.com/documentation/en-us/unreal-engine/animation-sync-groups-in-unreal-engine),
[Linked Layers](https://dev.epicgames.com/documentation/en-us/unreal-engine/animation-blueprint-linking-in-unreal-engine)
y [Game Animation Sample](https://dev.epicgames.com/documentation/en-us/unreal-engine/game-animation-sample-project-in-unreal-engine)
de Unreal 5.9. Adoptamos conceptos, no su implementación ni sus assets.

## Fronteras: no duplicar

| Elemento | Responsabilidad | Estado |
|---|---|---|
| Animator | Tracks TRS, interpolación, jerarquía | Implementado |
| Director | Un reloj base y una capa independiente, fundidos, máscaras, sockets | Implementado |
| StateGraph | Vincula estados declarados por el host con clips y transiciones; delega al Director | Implementado M47 |
| CycleMarkers | Fase entre dos marcas correspondientes del ciclo, cruce de vuelta incluido | Implementado M47; marcas del arte pendientes de más casos |
| PresentationClock | Cadencia artística separada del reloj físico | Implementado; integración completa pendiente |
| DirectorBank | Lector PLSDIR01 validado: rig, clips y muestras | Implementado |
| Skin | Skinning CPU y normales; referencia para el backend | Implementado |
| plusd-assets | Importación y validación de malla/pesos/formatos generales | Reutilizar |
| plusd-loading | Residencia y carga de assets; no elige poses | Reutilizar |
| plusd-vulkan | Paleta, deformación de vértices, color/sombras/reflejo | Piloto M35; no promovido |
| host / GameLogic | Intención, estados semánticos, velocidad, prioridades y eventos | Contrato del proyecto |
| Inspector | Biblioteca de clips, pausa, bucle, scrubbing, frente/lateral, rig y cierre de ciclo | Prototipo nativo Windows; datos evaluados en Rust |

Nada de volver a escribir Animator para un editor, ni un Director por personaje,
ni una máquina de estados por backend. Las decisiones de juego y el nombre de
cada clip viven en datos del proyecto. La ventana nunca ejecuta física.

## Leyes y metas de madurez

**A. Importación y autoría**
- [x] Banco acotado con TRS, jerarquía, nombres de clip, dimensiones, valores finitos y rechazo de truncamiento.
- [x] Bind y validación del grafo al cargar, no por cuadro.
- [x] Detectar raíz en una base/escala distinta; normalizar explícitamente en la herramienta y validar padres.
- [x] Inspección independiente de Blender y vista previa de articulaciones evaluadas por Rust.
- [ ] Formato posterior con identificadores de rig y hueso, hashes, tiempos por clip, curvas y marcadores por nombre.
- [ ] Exportación de acciones/NLA y variantes de ritmo desde Blender, sin duplicar bancos o assets.
- [ ] Retarget entre rigs y conversión de unidades/espacios; rechazar lo que no pueda demostrarse conservado.
- [ ] Importar malla, inverse bind y contratos de material para una vista previa skinned completa.

**B. Locomoción y máquina de estados**
- [x] StateGraph enlaza estado -> clip. Rutas explícitas, diagnóstico de estados no alcanzables y fundidos por conexión (M49).
- [x] Reposo, caminar, correr, atrás, lateral izquierda/derecha y giro en sitio: clips reales probados en el grafo CPU.
- [x] Loop y Once; solicitudes repetidas no reinician el reloj.
- [x] Fades interrumpibles desde la pose actual; velocidad y fase parametrizables.
- [ ] Arranque, frenada, cambio de dirección, giros 90/180, diagonales con Blend Space 2D.
- [ ] Semántica de correr/caminar, histéresis, pendiente y postura desde el host.
- [ ] Clips de salto, caída, aterrizaje, trepar, deslizar y recuperación, con rutas y estados por proyecto.
- [ ] Movimiento direccional y orientaciones independientes; probar cámara libre y cambios rápidos.

**C. Bucle infinito natural**
- [x] Ciclo modular acotado; no bucle bloqueante ni repetición que reinicie cada cuadro.
- [x] Mapeo de dos marcadores de contacto correspondientes al cambiar de ciclo.
- [x] loop_report mide diferencias TRS de extremos; cien mil solicitudes repetidas y fase válida.
- [ ] Convención de marcas de pie, manos y contactos; validar su orden y cobertura al importar.
- [ ] Velocidad en la unión, no solo pose del principio/fin; simetría o aperturas asimétricas artísticas.
- [ ] Contacto real sin patinar ni flotación, desplazamiento de pie en apoyo, error de suelo y pelvis.
- [ ] Múltiples cadencias y longitudes combinadas por marcadores; mezcla continua mientras cambia velocidad.
- [ ] Pruebas de aceleración, frenado, avance inverso, giro, salto de estado y pausa/retoma.
- [ ] Horas de ciclos sin aumento de RAM, derrame, deriva visible ni acumulación de estados.

**D. Capas, acciones y actuación**
- [x] Máscara por articulación, capa independiente, fundido de salida, una vez o loop, socket de modelo.
- [x] Peso 0 y 1 exactos; proteger regiones del cuerpo con pruebas de igualdad.
- [ ] Capas múltiples con prioridad explícita/cancelación, máscara por árbol, pesos aditivos y transiciones.
- [ ] Actuaciones específicas al equipar, portar, soltar, recuperar, interactuar, respirar y mirar; modelo y lógica fuera de la crate.
- [ ] Mantener piernas y apoyo al ejecutar acciones del torso; secuencia de recuperación con cuerpo completo.
- [ ] Notificaciones visuales, sonido/VFX y anclajes por evento; la simulación sigue siendo autoridad.
- [ ] IK de pie/mano, pendiente, obstáculos, pelvis, cadenas y límites anatómicos.
- [ ] Procedural secundaria, ropa/cabello y partes blandas, sin duplicar física.

**E. Reloj y renderer**
- [x] Cadencias disociadas (artística, contacto y física); pose interroga un reloj, no FPS renderizado.
- [ ] Paleta de pose vigente y anterior para cada pase (raster, sombras y reflejos); reproyección correcta.
- [ ] Recuperar M35 con camino legacy inalterado cuando esté apagado; medir su regresión histórica.
- [ ] Caché de pose y paleta por generación, sin asignaciones en actualización ni transferencias con contenido idéntico.
- [ ] Selección de actualización por relevancia fuera de cámara; no confundir animación con gameplay.
- [ ] Consumo CPU/GPU/VRAM, p95/p99, comparación A/B/A con misma máquina, escena y entrada.
- [ ] Nada de promover un piloto que pierda estabilidad o tenga errores Vulkan.

**F. Taller de animaciones**
- [x] Exportador de inspección que consume la pose real del Director (examples/director_inspect.rs).
- [x] Ventana nativa de inspección inicial (tools/animation/DirectorInspector.ps1), sin evaluator duplicado.
- [x] Vista previa de malla skinned con colores de cara y tres vistas (M48: caché bajo demanda, presupuesto y huella de origen). Cámara orbital continua, suelo/contactos, huesos seleccionables y máscaras coloreadas aún pendientes.
- [x] Grafo editable con estados, conexiones, selección de clip, ritmo, fase y fundido. Validación Rust y guardado con respaldo (M49).
- [ ] Timeline con marcas de contacto / eventos, preview visual de cambios, edición de capas y diagnóstico de pendiente.
- [ ] Generación de manifiesto/versionado del proyecto, exportar para runtime y reapertura sin errores.
- [ ] Herramienta de análisis visual con escenarios automatizados; vista juego en paralelo a vista previa.
- [ ] Posible Motion Matching, solo al tener biblioteca suficiente y métricas; no reemplazar la base sin necesidad.

## M52: motor de animación, sin lógica de juego

- Composición ordenada de hasta 16 capas externas por fase, con máscaras locales
  y validación previa del conjunto; la última capa domina en articulaciones comunes.
  Los relojes de base y acción siguen siendo independientes, sin reinicio por frame.
- El importador conserva STEP por defecto; cada estado puede declarar `interpolation`
  (`step` o `linear`). En ciclos cerrados con interpolación lineal se corrigen
  tangentes únicamente dentro del primer/último intervalo de muestra. Se preservan
  las poses clave, y una acción abierta no se convierte en bucle.
- `variants` (lista de clips cerrados) y `variation_cycles` (1..1000) seleccionan
  variantes en orden a cada vuelta. Mismo estado, misma fase y fundido de la receta.
  El editor permite configurar las dos propiedades y seleccionar interpolación.
- Las mezclas diagonales utilizan la fase alineada del clip secundario. Los
  marcadores disponibles se respetan; si faltan se usa fase normalizada.
- BakedActions valida PAC1..4 y compone los bancos de acciones externos sobre
  la paleta del Director antes de subirla. No duplica las muestras originales,
  respeta las máscaras de apoyo, mantiene la ruta GPU legacy al desactivar Director.
- IK de dos huesos explícito, objetivo en espacio modelo, polo y peso. Solo modifica
  rotaciones de la pose presentada; conserva longitudes, no decide contacto ni física.
  Cadenas no rígidas/inválidas se rechazan. El arte debe declarar los contactos reales.
- Cobertura del banco real: 21 clips, 2.219 muestras, 8.400 ticks de ciclos y 1.224
  muestras de ocho acciones existentes. Los ciclos lineales de locomoción reducen
  la diferencia local de tangentes cerca de la unión aprox. 97%; medida matemática,
  no certificado de contacto visual. Las acciones abiertas quedan como Once.
- El diagnóstico `PLUSD_ANIMATION_GALLERY=1` requiere replay fijo y Director activo;
  recorre el banco completo sin cambiar reglas del juego. 21 clips / 1.260 cuadros
  presentados en Vulkan, sin errores VUID/SYNC en el registro del laboratorio. Repetición final: 858 cuadros por modo y 15 eventos externos idénticos; 178.42/173.63 FPS a 720p con validación, no benchmark de producción. Editor probado con copia de receta y respaldo.

    cargo run --offline --release -p plusd-animation --example director_coverage -- BANK MOTION

Fronteras todavía abiertas: retarget automático entre rigs, extracción fiable de
marcadores y contactos desde el arte, autoría de clips que no existen, IK de
contacto configurado por personaje, ropa/cabello y validación visual prolongada.
No confundir soporte de reproducción con la certificación artística de cada clip.

## Uso inicial y prueba

Desde el workspace:

    cargo test --offline -p plusd-animation
    cargo clippy --offline -p plusd-animation --all-targets -- -D warnings
    cargo run --offline --release -p plusd-animation --example director_inspect -- BANK OUTPUT.json
    powershell.exe -NoProfile -STA -File tools/animation/DirectorInspector.ps1 -Preview OUTPUT.json -Manifest MANIFEST.json

El ejemplo de inspección exporta posiciones de todas las articulaciones ya
resueltas por Rust; el inspector muestra datos, no implementa otra animación.
El grafo se valida mediante verify_state_graph BANK "estado=clip;loop;1" ...
Los términos de la aceptación son por clip: cierre TRS no demuestra contacto
visual ni continuidad de velocidad; estos se miden por separado.
La ventana actual es prototipo de esqueleto, vista de malla y timeline; no sustituto de un editor
de animaciones completo. El renderer legacy del juego permanece activo hasta
cerrar la puerta de rendimiento de M35.


### Vista de malla M48

El ejemplo director_mesh reutiliza el decoder de plusd-cpu-kernels y Skin de esta
crate. PLSMPV01 es un formato temporal de inspección, no un asset de runtime:
colores de cara, índices, posiciones y normales evaluadas por Rust. La ventana
lee un cuadro y conserva materiales sólidos; no duplica skinning. La caché se
genera por clip, con límite de 256 MiB por clip y 512 MiB por carpeta, más SHA256
del banco, malla y pesos. Si difiere la identidad o se excede el presupuesto,
conservar el esqueleto es preferible a datos obsoletos. ASH con colores mixtos
requiere una vista texturizada futura. No equivale a iluminación PBR Vulkan.

### Grafo editable M49

StateGraph::bind_with_transitions valida rutas explícitas, duplicados, estados
inalcanzables y límites antes de iniciar. Una transición no declarada se rechaza
sin modificar la pose. La función opcional recipe de la crate decodifica y enlaza las mismas recetas del editor y del host. El ejemplo director_graph valida recetas JSON del taller
y recorre cada arista usando el mismo Director; no son reglas de juego. El editor
nativo DirectorGraphEditor.ps1 guarda solo recetas válidas y conserva copia
anterior; invalidez o modificación externa no sobrescriben la receta.
Pruebas de viaje a cada estado, cambio de fade y guardado con respaldo se hacen
en copias. Queda pendiente reproducir en la vista 3D la mezcla seleccionada y
conectar el consumidor Vulkan sin regresión.

### Contrato compartido M50

GraphRecipe (feature recipe) valida formato, estados, clips, rutas y ritmo sin
dependencia de ventana ni GPU. Tanto el editor como el binario Vulkan pueden
consumirlo; el juego decide cuándo solicitar el estado. El núcleo por defecto
permanece no_std y sin el parser JSON.

JointPalette utiliza el mismo producto de matrices que Skin y genera filas
afines en un búfer reutilizable; entrada inválida conserva filas anteriores.
Una escritura igual bit a bit no necesita transferencia. El ejemplo
director_graph comprueba estas paletas junto con el grafo. Falta aún encadenar
la cola Vulkan, historial y pases de render; los datos no prueban FPS.

### M51: consumidor Vulkan opcional (solo animacion)

El adaptador toma las senales de movimiento ya calculadas y selecciona clips,
transiciones y paletas. No modifica velocidad, colisiones, camara, controles
ni reglas del juego. La orientacion visual es independiente del estado fisico.
La receta y el banco se declaran como dependencias del recurso de escena.
El buffer reutiliza paletas actual/anterior y evita transferir datos identicos;
la ruta anterior permanece predeterminada y PLUSD_DIRECTOR=1 habilita el piloto.
Prueba local: 390 cuadros y ocho estados, sin mensajes VUID/SYNC en el registro;
228 pruebas del binario y Clippy correctos. Comparacion fija de 858 cuadros:
15 eventos externos identicos con director apagado/encendido; 181.17/175.11 FPS
(720p, RTX 3060, validacion habilitada; no equivale a certificacion global).
Pendiente: contactos IK en terreno irregular, capas de acciones adicionales,
y validacion visual de cada clip; no se amplian las reglas de juego.
### M53: cierre del laboratorio de animación

- Contactos: `FootContacts` calibra dos sondas por pie en bind pose y recibe
  suelo/transformación world-space del host. Apoyos autorales por estado, histéresis,
  ancla temporal acotada, descarte de teletransporte y límites de corrección. IK
  conserva orientación del pie y no escribe posición, física o cámara. Se probó
  pendiente en fixture CPU, no se afirma alineación de suela perfecta en toda malla.
- `GripContact` captura una relación de agarre del clip de referencia. La mano
  secundaria sigue esa referencia con límite y peso; la principal no se mueve.
  La capa opcional de torso respeta máscaras; acciones PAC conservan apoyos negativos.
- Eventos visuales de arranque, frenada y giro de 180° consumen señales existentes.
  Vault, vuelo, caída y recepción leen la fase de travesía ya existente; el host
  sigue decidiendo la trayectoria. El resto de acciones conserva fallback PAC.
- `RetargetPlan` valida nombres/alias, jerarquía, orientación y escala de bind;
  permite exportación offline con `director_retarget`, manifiestos SHA256 y salidas
  nuevas. Verificado en rig sintético diferente e identidad de rig real; una nueva
  criatura real exige un mapeo y revisión artística, no un resultado automático perfecto.
- Taller: marcadores editables y vista previa del fundido real Rust, scrubbing,
  fase, pose de origen, alturas y velocidades de sondas en espacio modelo.
- Banco de prueba real: 49 clips/2.943 muestras, 49/49 reproducidos en Vulkan.
  Seis señales de transición observadas. Eventos externos 15/15 idénticos,
  rutas de travesía 6/6 y 8/8 idénticas. Error acumulado de sonda en 280 soluciones
  7.71441→1.47273; 34 agarres 0.35230→0.13198, sin afirmar contacto perfecto.
  Replay 720p validado 180.76→178.08 FPS. Sin errores VUID/SYNC en registros.
- Resistencia de reloj acelerada: 216.000 ticks (60 minutos simulados), 8/8 estados,
  119 transiciones, 43 cambios de variante, paleta de 115 filas sin crecimiento ni
  valores no finitos. No equivale a 30/60 minutos de ejecución GPU reales.

    cargo run --offline --release -p plusd-animation --features recipe --example director_endurance -- BANK GRAPH MOTION 60
    cargo run --offline --release -p plusd-animation --features recipe --example director_retarget -- SOURCE_BANK SOURCE_MANIFEST TARGET_BANK TARGET_MANIFEST CLIP OUTPUT_BANK [ALIASES_JSON] [NEW_CLIP_NAME]

La producción de futuras acciones y el retarget de una criatura concreta siguen
siendo autoría, no reglas de motor; no se introduce lógica de juego. Los datos
artísticos, el banco y su receta se versionan en el proyecto propietario.
### M54: correccion visual de contactos y colision de pose

`PoseCollision` corrige volumenes de contacto autorales (capsulas corporales,
pares de extremidades y AABB visuales), tras las capas y acciones baked. Solo
escribe matrices de las cadenas afectadas; conserva raiz, longitudes, orientacion
final de mano y el resto de las filas. Tiene presupuesto fijo, sin asignaciones
por tick, y descarta propuestas que empeoran la penetracion. No sustituye al
motor fisico, ni detecta cada triangulo de ropa o del accesorio.

La receta de colision es opcional por escena (`animation_director.collision`).
`PLUSD_ANIMATION_COLLISION=0` permite A/B; la galeria es cruda salvo
`PLUSD_ANIMATION_COLLISION_GALLERY=1`. El banco de la aplicacion calibra brazos
y antebrazos; los contactos de pies ya tienen su propia capa M53.

Prueba con 49 clips, 2.943 muestras autorales, 26/26 poses detectadas corregidas
por las sondas (0.794807 a 0.000000). Ocho comparaciones de imagen y cuatro
vistas reales de malla via SUPER GRAFO. En Vulkan 2.940 cuadros de replay:
60 correcciones, 14.728252 a 1.322055, 0 rechazos y 0 fallback. Replay de 858
cuadros: 36 correcciones, 8.768084 a 0.778730; 15/15 eventos externos identicos.
Sin VUID ni SYNC; 173.44 FPS sin guardia vs 161.36 con guardia (una pasada,
720p, no una certificacion de rendimiento). La resistencia continua queda
pendiente, y nuevas criaturas requieren calibracion de sus propios volumenes.


### M56: transiciones de capas externas

`PoseBridge` guarda la ultima pose compuesta (TRS local) y funde hacia el
nuevo objetivo incluso al interrumpir la transicion. Conserva la raiz objetivo,
no reinicia reloj ni mueve al actor. Se aplica antes de contactos/agarre; la
receta `presentation.traversal_fade` es optativa. Los cues opcionales
`walk_to_run` y `run_to_walk` distinguen cambio de marcha de arranque/frenada.
El inspector y auditor pueden revisar una pose central por clip desde cuatro
vistas (`PLUSD_ANIMATION_AUDIT_ALL_VIEWS`). No añade reglas de juego.
Banco real 93 clips, 4.319 muestras, 8 slots PAC. Galeria 5.580 cuadros,
93/93 clips registrados, 61 cuadros con contacto y 110 correcciones,
1.844692 a 0.000000 segun sondas, cero VUID/SYNC. Pistas de travesia
6/6 y 8/8 identicas, 9 puentes observados; 15/15 eventos de patio identicos.
Resistencia de 30/60 minutos y contactos de accesorios complejos pendientes.
### M62: seguimiento secundario amortiguado

`SecondaryPose` es una capa opcional de rotaciones locales tras la composicion
artística y antes del IK. `FollowRecipe` declara joints, vida media y limite
angular; un contacto protegido y su cadena de ancestros no pueden filtrarse.
Raiz, traslacion, escala, relojes, reglas y colisiones quedan intactos. Reserva
estado por joint al construir; no asigna por tick. Reinicia ante una discontinuidad
explicita o un salto temporal de 250 ms o mayor. La receta de presentacion
`secondary_follow` agrega automaticamente los probes y cadenas de pies, el
agarre y su driver a los protegidos. Sin receta, no cambia el comportamiento.

La auditoria independiente con rig de 115 joints en M62 comprobo 360 ticks de
joints filtrados, retraso maximo 0.049436 rad y 18 joints protegidos + raiz
identicos. Banco candidato 100 clips y 4.686 muestras, 8 slots PAC; 6 nuevos
clips no presentaron penetraciones segun sondas. No es un simulador de ropa ni
un cambio de GameLogic. El seguimiento complementa, no sustituye al clip autoral.

### M63: pistas de marcadores del reloj autoral

`AnimationEvents`/`MarkerTrack` permiten a un host asociar IDs opacos a fases
normalizadas de clips. Opt-in mediante `Director::advance_marked` o
`StateGraph::advance_marked`; la seleccion de variantes y los relojes originales
no cambian. Entrada al frame cero, cruces, cierre y vuelta de bucle se ordenan;
pausa y seek no retroemiten. El buffer acotado se reserva una vez, limita
emisiones por tick y contabiliza descartes, incluso varios bucles en un salto.
Una tolerancia numerica inferior a una millonecima de fase evita duplicar o
retrasar cruces por redondeo. Los layers de fase externa y el reproductor de
inspeccion son silenciosos; el host es quien consume los marcadores y decide
si representan audio, VFX u otra presentacion. No se agrega ningun efecto,
regla de juego ni trigger de daño al motor.

Auditoria de cinco marcadores de una frase Blender real de 73 cuadros: 5/5
IDs exactos por reloj a 24, 60 y 120 Hz; cuantizacion maxima 0.001 ms, 8.333 ms,
0.001 ms respectivamente en ese banco (no latencia del juego). Pruebas de
pausa, seek, overflow y giro de variantes conservan el reloj y matrices del
Director original. El despacho es de base; las capas externas requeriran
un seguimiento explicito independiente si se necesitan eventos de capa.

### M64: mascaras jerarquicas y prioridades explicitas

`JointMask::subtrees` prepara pesos locales por ramas: las inclusiones
superpuestas toman el maximo, las exclusiones ganan, y `protect_paths`
retira el joint protegido y sus ancestros del peso de esa capa. No confundir
una mascara local con fijar un joint en el mundo si otro layer mueve un
ancestro. `PriorityLayer` ordena hasta 16 capas por prioridad explicita,
rechaza prioridades duplicadas y reutiliza el compositor existente sin
asignaciones por frame. La capa superior de peso parcial no elimina
bruscamente a la inferior; funde con ella. Una solicitud invalida no
modifica la pose ni el reloj. El adaptador Vulkan usa ahora la misma
construccion de mascaras y conserva el orden de presentacion anterior
(diagonal, hold, cue anterior, cue actual, travesia, cola aerea).

Auditoria del banco candidato real M62: 100 clips, 115 joints, 240 ticks
a 60 Hz, tres capas de torso, cabeza y brazo sobre una marcha. Seis
permutaciones exactas frente al compositor ordenado: 165600 matrices;
12960 matrices de apoyos y rutas protegidas intactas. Cambios visibles en
cabeza (0.123217) y mano (0.141896), maximo delta de componentes de matriz,
no una medida de calidad artistica. 48 tests de crate con recipe y 228
del binario Vulkan; Clippy y estructura aprobados. No cambia el banco
oficial, ni GameLogic, ni sustituye una revision visual de la marcha.

    cargo run --offline --release -p plusd-animation --example director_priority_audit -- BANK_M62

### M65: movimiento relativo aditivo

`AdditiveComposer` compone hasta ocho capas sobre una pose local recien
evaluada, antes de IK y contactos. `AdditiveLayer` declara clip, phase, fase
neutra, mascara y peso. Traslacion: diferencia local respecto a la referencia;
rotacion: delta quaternion local con arco corto; escala: razon ponderada.
Peso cero y fase neutra conservan bits. Se reserva scratch y paleta al
construir, no se asigna por tick. Se rechazan entradas invalidas, escalas
fuera de limites y matrices no finitas sin comprometer la pose anterior.
La composicion es ordenada y debe aplicarse una vez por pose nueva; repetirla
sobre la misma pose podria acumular movimiento. Los relojes no cambian.
Para mantener un contacto global, usar `JointMask::protect_paths` en cada
capa; el host debe decidir las fases, no el motor.

Banco candidato real M62: bucle organico de contencion sobre marcha
corregida, 240 ticks a 60 Hz, 19656 actualizaciones articulares, 2160
matrices protegidas identicas y 240 recomposiciones exactas. Delta matricial
maximo 0.0128432; no mide calidad artistica. 51 pruebas con recipe, 50 sin
recipe, 228 del binario Vulkan, Clippy y estructura aprobados. API optativa
en el Director original; no se activa aun una receta en el juego oficial.

    cargo run --offline --release -p plusd-animation --example director_additive_audit -- BANK_M62

### M66: sincronizacion por varios hitos de ciclo

`CycleLandmarks` acepta de 2 a 16 IDs autorales unicos (fases ordenadas de
0 a menos de 1). Mapea de forma circular el intervalo entre hitos equivalentes,
incluyendo el cruce de vuelta. Si los IDs o el orden ciclico no coinciden,
el grafo conserva el fallback de dos `CycleMarkers`, y en ausencia de
ambos usa fase normalizada. `phase_alignment` informa cual se uso; la
consulta de capa diagonal y la solicitud de estado comparten la misma
ruta. No cambia la duracion ni la velocidad de las reglas del host, ni
reinicia una solicitud repetida. El JSON de estado acepta `landmarks`;
la variante de clip con otro timing requiere su propia pista y queda
intencionadamente fuera de esta union.

Auditoria real M62: cinco ciclos (marcha, carrera, retroceso, izquierda,
derecha). Dos sondas por pie, umbrales de la receta 0.035/0.065 en modelo
y muestreo autoral; IDs 0/1 entrada/salida pie 0, 2/3 pie 1. Las cinco
pistas candidatas tienen cuatro eventos y el mismo orden ciclico.
2400 cambios de estado con fase alineada, 2400 entradas de fundido
identicas a la pose anterior, 24000 ticks de fundido finitos y 80 hitos
exactos. Receta candidata separada: 8 estados, 24 rutas, 115 huesos,
2880 ticks nativos CPU, escrituras repetidas estables. 55 pruebas de
Animation con recipe, 53 sin recipe, 228 binario; Clippy y estructura.
Los pasos laterales tienen sondas bajo el plano modelo hasta -0.024 m;
la sincronizacion de fase NO demuestra ausencia de patinaje, penetracion
ni calidad artistica. Falta revisar apoyo mundo/IK, cambios bruscos e
integrar la receta candidata si supera la inspeccion visual. No cambia
la escena oficial ni el runtime instalado.

    cargo run --offline --release -p plusd-animation --features recipe --example director_gait_audit -- BANK PATIO_RECIPE [GRAPH_IN GRAPH_CANDIDATE_OUT]

### M67: guardia de suelas y medicion horizontal

`FootContacts::enable_floor_guard` optativa, despues del anclaje existente:
mide las dos sondas contra la superficie consultada, propone elevacion
vertical dentro de max_vertical y solo acepta una correccion IK si reduce
la penetracion, no empeora ninguna sonda y desplaza horizontalmente cada
una 5 mm como maximo. Si el objetivo es inaccesible o desconocido, no fuerza
el hueso. Reutiliza la IK de dos huesos y restaura exactamente las rotaciones
si la propuesta se rechaza. No mueve la raiz, no sustituye la fisica del
juego y no ancla el pie en vuelo. La opcion de escena
`presentation.contacts.floor_guard` es false por defecto. La auditoria
optativa informa profundidad antes/despues; ContactReport separa el error
horizontal del ancla del vertical.

Banco real candidato M62: cinco marchas, 60/120 Hz, dos ciclos por caso,
trayectorias de actor simuladas y pendiente 0/3.5%. 3000 matrices de raiz
identicas. 383 correcciones de suelo, 0 rechazos; integral de profundidad
de sondas crudas 0.048171 m*s, IK anterior 0.032634 m*s, guardia 0.
Pico 24.46 -> 19.30 -> 0 mm en los casos medidos. Error horizontal integrado
del ancla 1.076915 -> 0.170648 m*s con el IK existente, conservado por la
guardia; cambio horizontal adicional maximo 0.003 mm. No son mediciones de
la escena real. 56 pruebas con recipe, 54 sin recipe, 228 binario, Clippy
y estructura. Receta candidata separada, sin sustituir runtime oficial.
Faltan inspeccion visual y transiciones sobre terreno real antes de
afirmar ausencia de patinaje en todo el juego.

    cargo run --offline --release -p plusd-animation --features recipe --example director_floor_audit -- BANK PATIO_RECIPE

### M68: verificacion Vulkan de locomocion y guardia de suelas

Copia independiente del fixture Patio, RTX 3060, 1280x720, banco candidato de
100 clips con grafo M66 y guardia M67 A/B. Replays de 858 cuadros con entrada
fija, navegacion multidireccional y efectos: 14/14 eventos externos
identicos, secuencia de estados igual, cero VUID/SYNC. 7 consultas de cambio
con alineacion de hitos; las fases candidatas se registran para inspeccion,
no sobrescriben una transicion de reinicio. Guardia: 1680 comprobaciones
en el resumen del cuadro 840, 112 correcciones, 0 rechazos, suma de profundidad
de sondas 2.359519 -> 0.000222 m (suma temporal discreta, no pico por pie).
183.94 y 182.81 FPS en la ventana de pacing (A/B una pasada con
validacion), p95 7.217 -> 7.129 ms, sin cuadros tardios para 60 Hz; no es una
prueba de resistencia ni garantia general. Capturas de framebuffer en una
camara de inspeccion temporal muestran la misma escena con diferencias en
piernas; no demuestran por si solas ausencia de deslizamiento continuo.
Se restituyo la configuracion del fixture y no se toco Runtime oficial.

La auditoria opcional guarda su flag al iniciar, sin consultar variables
de entorno en cada tick. Repeticion de 858 cuadros con binario final:
traza completa de estados, eventos, contactos y guardia identica, 0 VUID/SYNC.
SHA256 binario final FB751A4391FD01DB9574DF651693294621947ADEB277DD5CC26DAC8B1C6149EC.
228 pruebas del binario, Clippy y estructura aprobados.

### M69: respuesta corporal coordinada

`BodyBalance` recibe tres senales normalizadas elegidas por el anfitrion.
Cada articulacion declara tres vectores de rotacion local, vida media y
angulo maximo. Respuesta exponencial por segundos, contra-rotaciones
autoralmente configurables y memoria independiente por joint. Reserva
estado al construir; no asigna por cuadro. Valida raiz, paths protegidos,
duplicados, rangos y senales. Solo rotaciones locales; no desplaza la raiz
ni altera reloj, escala o reglas. La receta optativa
`presentation.body_balance` recibe marcha frontal, lateral y giro,
normalizados por los datos existentes, antes de IK de pies y agarre.
Se desactiva durante acciones/travesias para no sustituir su actuacion.
Las discontinuidades reinician el estado. No simula fisica del equilibrio.

Candidato v2 del rig real M62: 10 joints de pelvis, columna, cuello,
cabeza, claviculas y brazos; ejes de bind calibrados hacia -Z/+X.
Cinco marchas, 60/120 Hz, 1500 raices y relojes identicos, 15000
actualizaciones articulares, maximo 0.041 rad por joint. Integral horizontal
0.069575 -> 0.070364 m*s (variacion +1.14%, dentro del presupuesto previa),
penetracion residual 0/0, rechazos 5 -> 0. La capa da respuesta sutil,
no reemplaza animacion creada en Blender. 59 tests con recipe, 57 sin,
228 binario, Clippy y estructura.

Replay Vulkan candidato M69 en copia de Patio, 858 cuadros, 14 eventos
externos y todos los cambios de estado iguales a M68, 0 VUID/SYNC.
10 joints activos; 113 correcciones de suela sin rechazos, residual
2.364721 -> 0.000222 m acumulado, equivalente al residual M68.
Error acumulado de contacto 3.03412 -> 3.06591; agarre 0.48244 -> 0.44569,
muestras de una sola pasada, no certificacion universal. Pacing 178.28 FPS
con validacion; el tiempo real varia por carga. Receta v2 queda candidata
separada, runtime oficial intacto. Falta revision artistica de actuacion
completa, pelvis, hombros y brazos en las acciones especiales.

    cargo run --offline --release -p plusd-animation --features recipe --example director_balance_audit -- BANK MANIFEST PATIO_RECIPE [CANDIDATE_OUT]

### M70: giro superior incluso sobre acciones baked

`UpperAim` recupera la pose affine final y gira subarboles anidados alrededor
de sus pivotes, con pesos de yaw/pitch y amortiguacion. Se aplica despues de
PAC y antes de la correccion visual de colision; conserva las filas ajenas
a las ramas seleccionadas, raiz y piernas, sin reconstruir o mover la
fisica. Los giros usan la orientacion de vista relativa al actor mas una
anticipacion acotada del giro y contrapeso lateral. En galeria/travesia
o camara libre se reinicia. No decide acciones ni cambia la direccion del
disparo. La opcion `animation_director.upper_aim` es declarativa.

`animation_director.enabled_by_default` activa la receta sin variable de
entorno; si no se declara conserva la conducta anterior. PLUSD_DIRECTOR=0
permite desactivar, =1 activar manualmente; el plan de carga comparte
la decision. Evita que el lanzador normal siga usando la ruta antigua.

Prueba de la copia del proyecto oficial: 100 clips, 115 joints, 8 PAC,
858 cuadros Vulkan con PLUSD_DIRECTOR ausente, 14 eventos, cero VUID/SYNC.
Giro observado hasta 0.3096 rad en muestras de auditoria, 83 matrices de
rama superior incluidas durante PAC; guardia 113 correcciones sin
rechazos, error residual 0.000222 m acumulado. Pacing 178.23 FPS con
validacion (no certificacion general). 61 tests de Animation con recipe,
59 sin, 228 del binario, Clippy y estructura aprobados. La instalacion
del juego se verifica por separado con respaldo.

### M71: pelvis visual independiente y ritmo de torso sobre PAC

La orientacion visual inferior ya no queda fijada a la camara cuando una
receta upper_aim declara `cadence`. El root visual conserva posicion y
simulacion, amortigua la orientacion de giro y tiene un desfase lateral
autoral acotado. El torso compensa la vista y superpone ocho claves
periodicas de yaw, pitch y roll de marcha y ocho de reposo, con fundido
segun peso de viaje. Cadencias interpoladas en bucle, no aleatorias.
Se aplica sobre la paleta final incluso durante PAC; no altera el reloj
de marcha o la direccion de combate. El ajuste de la escena oficial del
candidato limita pelvis a 0.48 rad, torso a 0.85 rad, roll a 0.32 rad,
y conserva la guardia de pies/colisiones.

Replay Vulkan de 858 cuadros de una copia de la escena oficial: 14 eventos
y estados identicos a M70, cero VUID/SYNC; 117 correcciones de suelo,
0 rechazos, profundidad residual acumulada 0.000222 m. En muestras de
auditoria se observo yaw superior de 0.527839 rad y roll 0.098115 rad
sobre PAC. Comparacion framebuffer con misma entrada/camara: 75 capturas
por variante, diferencia visible en pelvis, inclinacion del torso y
hombros durante desplazamiento lateral. 62 tests Animation con recipe,
60 sin, 228 binario, Clippy y estructura. Cambio presentacional; no es
una nueva animacion Blender ni certificacion de cada clip por artista.
