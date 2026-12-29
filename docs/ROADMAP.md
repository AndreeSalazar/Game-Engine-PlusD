# Roadmap de calidad visual y juego para PlusD

El primer [grafo Vulkan](GRAFO-VULKAN.md) ya selecciona trabajo opcional y permite medir siete intervalos de GPU. Las siguientes pruebas de estabilidad, materiales y reconstrucción se definen en [Cadencia Vulkan](CADENCIA-VULKAN.md). Los criterios de adopción y la propuesta sobre presupuesto perceptual se conservan en la [ley de PlusD](LEY-DE-INGENIERIA-PLUSD.md).

Para simulación, colisiones y destrucción persistente en Nieves, consulta el [roadmap de física](FISICA-ROADMAP.md).

## Norte y alcance

PlusD busca producir juegos propios con una ruta Vulkan nativa prioritaria y una escena fotorrealista de alcance controlado. “Nivel AAA” es una combinación de contenido, arte, animación, herramientas, estabilidad, rendimiento y presentación. No existe un porcentaje universal ni un conjunto finito de shaders que garantice ese resultado.

Las referencias de RAGE, Unreal Engine y otros juegos sirven para identificar problemas y técnicas de alto nivel. El roadmap no supone acceso a algoritmos privados ni copia de shaders propietarios. Los recursos del juego final deben ser originales o tener una licencia que permita su uso.

## Punto de partida registrado

La bitácora [ESTADO_COSTA.md](../projects/Costa%20PlusD/ESTADO_COSTA.md) describe:

- Render nativo Vulkan con pases de sombras, escena HDR y composición; cielo y clima; agua con ondas, espuma y reflexión en pantalla; luces locales; oclusión de pantalla y difusión de piel aproximadas.
- Materiales PBR por píxel para parte del personaje y respuesta diferenciada para piel, tela, ojos y cabello.
- Mandy con 112 poses y 966 huesos en una prueba de inspección. El pelo registra 23.583 hebras y 924 de cejas, representadas como cintas; hay oscilación secundaria, pero no una simulación de groom completa.
- Escena Paseo de costa con vivienda, calle, muelle, palmeras y hierba locales. La cobertura, las colisiones, la interacción con una lancha y los NPC siguen parciales.
- Pruebas Vulkan en RTX 3060 a 1280×720 y reportes de tiempo por pase. Los números son específicos a cada captura, cámara, versión y equipo.

Estos registros demuestran subsistemas funcionales y prototipos. No prueban todavía calidad de imagen AAA estable en movimiento, GI completa, un mapa de mundo abierto, una demo acabada ni compatibilidad de producción.

## Hitos ordenados por prioridad

### P0 — Escena de referencia y medición

**Objetivo:** conseguir comparaciones repetibles antes de ampliar contenido o coste de render.

**Trabajo:** usar `projects/Costa PlusD/Assets/Paseo.scene.json` como escena pequeña de referencia; fijar replay de movimiento, ciclo de luz, resolución y estado de historia; guardar hardware, driver, CPU, memoria, mensajes de validación y tiempos GPU. `tools/profiling/plusd-profile.ps1` automatiza build ash offline y pasadas de 600 cuadros útiles más 60 de drenaje para sol a las 16:00 y noche a las 21:00; genera logs y JSON ignorados en `No incluye/Perfiles Vulkan/`. La pasada inicial es 1280×720; `-Reference2x` mide 2560×1440.

**Cierre:** completar las dos pasadas sin mensajes de validación ni ventanas GPU ausentes; revisar capturas comparables de día/noche en reposo/movimiento y registrar defectos visuales. Los tiempos disponibles ahora son CPU total del proceso y medias GPU de sombras, escena y composición/historial por bloques de 60 cuadros; todavía no son percentiles CPU/GPU por cuadro ni captura automatizada de frame. La meta futura de 1080p/30 FPS (33,3 ms por cuadro) es un presupuesto inicial, no una promesa ni criterio para el equipo actual.

**Contrato del carril:** qué hace, consume, entrega, por qué existe, archivos dueños y prueba de salida están en [QUALITY-BASELINE.md](QUALITY-BASELINE.md).

### P1 — Vulkan fiable y mantenible

**Objetivo:** que ash pueda ser la ruta principal sin fallos de ciclo de vida ni dependencias frágiles entre pases.

**Trabajo:** crear y destruir recursos con dueño claro; completar abrir, redimensionar, minimizar/restaurar y cerrar; verificar swapchain, formatos, colas y límites del dispositivo; documentar barreras y sincronización; informar errores con contexto; conservar un modo de validación y temporizadores GPU.

**Cierre:** la escena de referencia completa su recorrido repetible con validación Vulkan sin errores reportados, sin lecturas/escrituras fuera de orden y sin reconstrucciones incompletas de targets. Solo entonces cambiar “preview” y considerar Vulkan como backend predeterminado. Vulkan deja explícito al programa el control de sincronización de recursos y colas; esa responsabilidad debe estar encapsulada y documentada.

### P2 — Contrato de assets y materiales

**Objetivo:** conseguir que un artista pueda importar y revisar materiales sin depender de identificadores accidentales del renderer.

**Trabajo:** formalizar glTF/GLB y perfiles propios; documentar espacio de color; importar albedo/base color, normal, roughness, metalness, AO, emissive y opacidad; validar UV/tangentes; generar mips con bordes de atlas correctos; procesar alfa opaco, recortado y mezclado; añadir streaming de textura y diagnósticos de material.

**Cierre:** escena de prueba con madera, roca, metal, vidrio, agua, vegetación, piel y tela; mapas y perfiles verificables; materiales estables a distintas distancias y sin costuras de atlas.

### P3 — Estabilidad temporal y reconstrucción de imagen

**Objetivo:** eliminar parpadeo, bordes quebrados y estelas durante cámara y animación en movimiento.

**Trabajo:** añadir jitter de cámara coherente, vectores de movimiento para cámara/objetos/personajes, historial con rechazo por profundidad, normales y desoclusiones, filtro temporal o TAA y escalado temporal opcional. Medir cabello, hojas, agua y finos detalles por separado; permitir un modo espacial de comparación.

**Cierre:** secuencia idéntica de cámara y movimiento con comparación de referencia sobremuestreada; sin estelas persistentes, parpadeo severo ni doble imagen en los casos definidos. El escalado temporal necesita datos de movimiento y acumula información entre cuadros; no se valida solo con una captura estática.

### P4 — Iluminación y respuesta de materiales

**Objetivo:** dar coherencia de luz entre objetos y entre interiores/exteriores, no solo agregar filtros.

**Trabajo:** consolidar exposición y gestión de color; luz direccional, cielo y luces locales; sombras estables y filtradas; oclusión de contacto; reflejos dentro y fuera de pantalla; rebote indirecto práctico con probes/SSGI y una vía de mayor calidad opcional; niebla, nubes y sombras de nubes; vidrio y translucencia con límites explícitos.

**Cierre:** interiores y exteriores coherentes a día, noche y lluvia; un objeto fuera de pantalla aporta reflejo o rebote mediante el sistema seleccionado; una luz local proyecta sombra; medir cada pase y ofrecer perfiles bajo/medio/alto. El ray tracing de hardware queda como opción según capacidad, no requisito para la primera vertical slice.

### P5 — Personajes, cabello y animación

**Objetivo:** que el protagonista resista primeros planos y movimiento.

**Trabajo:** mejorar mapas de piel, espesor y roughness; ojos/córnea; cabello con guías y hebras, filtrado estable, sombras/transmisión, LOD de hebras a cards, recorte y colisión; ropa y deformación; IK de pies; locomoción con aceleración/frenado y transiciones; animación facial donde haya assets.

**Cierre:** caminar, girar, detenerse y cambiar de luz sin artefactos visibles en raíces, hombros, pies o silueta; capturas frontal, perfil y contraluz en movimiento; presupuesto de GPU y memoria registrado. La documentación de Unreal separa simulación, interpolación, visibilidad, iluminación y composición del groom, y recomienda LOD a cards cuando las hebras no caben en el presupuesto.

### P6 — Mundo y streaming

**Objetivo:** ampliar Costa hacia sectores sin cargar el mapa entero a la vez.

**Trabajo:** partición de mundo, carga asíncrona, límites de memoria, culling, instancing, LOD de mallas, HLOD/proxies, colisión por distancia y transición entre sectores. Mantener un sector de prueba y logs de lo que entra/sale.

**Cierre:** recorrido definido cruza varias celdas sin pausas largas, objetos que aparezcan de golpe ni crecimiento sostenido de memoria. Un mapa grande se construye y valida por sectores; no se resuelve colocando todos los assets de una sola vez.

### P7 — Vertical slice jugable

**Objetivo:** convertir los sistemas en un juego corto y completo.

**Contenido:** protagonista con controles y animación; casa y costa; muelle; uno o dos NPC; interacción y un trayecto corto en lancha; audio, UI, cámara, colisiones y objetivo legible.

**Cierre:** una persona puede iniciar, recorrer, completar el objetivo y cerrar la aplicación; hay evidencia capturada en el backend Vulkan y un perfil por escenario.

### P8 — Puerta de calidad y distribución

**Objetivo:** evitar regresiones y empaquetar una build repetible.

**Trabajo:** perfiles de hardware; límites de VRAM/RAM; tiempos por pase; carga inicial y caché de shaders; validación de formatos; registro de fallos; opciones gráficas y fallback; licencias y créditos de assets.

**Cierre:** builds limpias documentadas para las plataformas declaradas; recorridos y capturas de control; ningún asset sin procedencia/licencia registrada; sin errores críticos en la puerta de calidad definida.

## Dependencias

P0 precede a todos los demás hitos. P1 permite que Vulkan sostenga las pruebas. P2 y P3 alimentan P4/P5. P6 empieza cuando haya una escena y carga de assets medibles. P7 integra sistemas ya validados. P8 acompaña cada hito y no se deja solo para el final.

## Herramientas de creación en Blender

El [plan de automatización y Live Link](BLENDER-LIVE-LINK.md) acompaña a P2 con una puerta de prueba. La vista en vivo se abre después de validar la escena en el ejecutable, la ventana de P1 y los datos de P2. P5 aporta poses y clips para personajes, P6 permite probar barrios por sectores y P8 verifica que el juego distribuido arranca por separado. El enlace es opcional para jugar y medir P0.

## Referencias técnicas públicas

- [Lumen: iluminación global y reflejos](https://dev.epicgames.com/documentation/en-us/unreal-engine/lumen-global-illumination-and-reflections-in-unreal-engine): rebote difuso, reflejos indirectos, iluminación del cielo y coste.
- [Escalabilidad de Groom](https://dev.epicgames.com/documentation/en-us/unreal-engine/groom-scalability-and-performance-with-unreal-engine): etapas de hebras, presupuesto, simulación y niveles de detalle.
- [Temporal Super Resolution](https://dev.epicgames.com/documentation/en-us/unreal-engine/temporal-super-resolution-in-unreal-engine): reconstrucción entre cuadros, movimiento, rendimiento y límites temporales.
- [World Partition](https://dev.epicgames.com/documentation/en-us/unreal-engine/world-partition-in-unreal-engine): celdas de mundo y streaming por distancia.
- [Especificación Vulkan: sincronización](https://docs.vulkan.org/spec/latest/chapters/synchronization.html): dependencias de ejecución, memoria y barreras que la aplicación debe expresar.

Estas fuentes describen sistemas concretos de Unreal y Vulkan. Se usan como referencia para dividir el trabajo de PlusD, no como afirmación de que PlusD ya reproduzca sus resultados.
