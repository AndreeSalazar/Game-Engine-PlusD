# Ley de Ingeniería Maestra: Linterna Vectorial (LV 0.1)
**Autor y dirección:** Eddi Andreé Salazar Matos | **Proyecto:** Game Engine PlusD / VOID WORLD | **Fecha:** 29 de diciembre de 2026.
**Estado:** contrato experimental. Primer nivel implementado; recuperación óptica completa y promoción pendientes.
**Maqueta aprobada:** https://plusd-linterna-vectorial.appealingswift9.chatgpt.site

## Ley fundamental
Lo que la cámara no necesita representar no tiene por qué dibujarse. Su ausencia visual nunca constituye inexistencia física, narrativa ni óptica. Blender determina la identidad, los materiales y las propiedades; PlusD decide el trabajo necesario según evidencia actual, no por sectores rígidos ni desactivación del mundo.

## Jerarquía de autoridad
| Nivel | Responsabilidad | Prohibición |
|---|---|---|
| H0 Mundo soberano | Identidad, posición, física, animación, IA, historia, tiempo. | La cámara no puede borrar, pausar ni alterar la simulación. |
| H1 Atlas espacial | IDs generacionales, límites, nodos padres/hijos, referencias a geometría, materiales y residencia SSD/RAM/VRAM. | Un punto es un índice, no una prueba de visibilidad; un padre contiene sus hijos. |
| H2 Director de cámara | Pose, lente, alcance, resolución, velocidad angular, cambio de plano. Genera volumen y haces de consulta. | No depende de zonas manuales. No altera el alcance artístico aprobado. |
| H3 Recuperador vectorial | Traversal jerárquico, prueba de planos, haces con profundidad, visibilidad demostrada y estado incierto. | Un rayo que no intersecta el centro no justifica descartar una superficie. |
| H4 Guardia de reserva | Predice giro/movimiento, prepara nodos cercanos y destinos TP con presupuesto; conserva datos vigentes. | Reserva no equivale a dibujar. No libera recursos en vuelo ni comparte historial incompatible. |
| H5 Ejecutor GPU | Lista de rangos verificados, indirect draw futuro, LOD explícito, material, instancia. | No debe gastar trabajo primario en nodos demostrablemente ocultos. |
| H6 Consultas independientes | Luz, BVH, reflejos, transmisión, sombras, audio y física por sus propios dominios. | Nunca usar el conjunto de la cámara principal como universo de rayos. |

## Reglas LV
- LV01 Identidad: cada nodo referenciará versión y grupo de geometría; los cambios de pose, fractura, escala o streaming invalidan límites e historial.
- LV02 Contención: cada AABB padre encierra a todos sus hijos, incluido margen de deformación comprobado. Desconocido = parcial, nunca rechazo.
- LV03 Principio de exclusión: para planos p=(n,d), rechazo solo si max(n·x+d)<0 en toda la caja conservadora; aceptación integral cuando min>=0 para todos. Si cruzan el plano o hay incertidumbre, descender. Sin usar solo el centro.
- LV04 Recuperación óptica: los haces son una búsqueda espacial de candidatos. Para descartar por oclusión debe demostrarse cobertura completa de la proyección y profundidad conservadora por opacos actuales. Los rayos aislados son señales de prioridad, nunca pruebas de ausencia. Usar Hi-Z con intervalos válidos, considerar transparencia, huecos y recortes alpha.
- LV05 Estado: LATENTE -> RESERVA -> CANDIDATO -> VISIBLE. Fuera del volumen o demostrablemente oculto => no dibujar pase primario; incertidumbre => candidato. VISIBLE puede volver a RESERVA; ninguna transición elimina su identidad.
- LV06 Tiempo: pose y lente por frame; margen adaptativo de anticipación según velocidad angular y latencia I/O medida. Cortes/TP/destrucción invalidan consultas temporales. Sin agujeros ni aparición tardía tras girar 180°.
- LV07 Memoria: precarga SSD asíncrona, RAM de referencia, VRAM residente por presupuesto y uso, no cargar todo permanentemente. La cámara solicita; el gestor de recursos concede, prioriza y retira tras vallas Vulkan. C07 objetivo inicial <=10 GiB de 12 GB; no sacrificar calidad sin preset explícito.
- LV08 Óptica: luces y reflejos fuera de campo siguen existiendo incluso si no dibujan en raster principal; sombras y BVH conservan casters/receptores necesarios. Reflejos tienen cámara propia.
- LV09 Rendimiento: CPU prepara grupos; GPU procesa listas, luego se evaluará indirect draw/compute y Hi-Z. Medir ambos costes; no sumar FPS de bancos ni presumir que más jerarquía siempre es mejor. Comparar frente a ruta plana y sin recorte.
- LV10 Soberanía y promoción: arquitectura modular, flags reversibles, límites explícitos, evidencias, sin promoción automática; no romper master ni exportar como producto final sin pasar todas las puertas relevantes del EXAMEN CINE.

## Fases y responsabilidades
| Versión | Entrega | Estado |
|---|---|---|
| LV 0.1 | Jerarquía binaria de rangos ya creados, AABB conservadora, recorrido iterativo con escape, aceptación/rechazo de subárboles, orden de dibujo intacto. Flag PLUSD_VECTOR_LANTERN=1 exclusivo de color no planar, no de sombras. | Implementada en banco; 43/43 pruebas, Clippy; GPU A/B pendiente. |
| LV 0.2 | Agrupación espacial real independiente del orden de exportación, identidad estable, límites para dinámicos y métricas de nodos/triángulos/draws. | Pendiente |
| LV 0.3 | Haces volumétricos, oclusión conservadora Hi-Z (sin ocluir por vidrio/recortes no probados), invalidación por giros y cambios de profundidad. | Pendiente |
| LV 0.4 | Reserva predictiva, residencia RAM/VRAM, streaming SSD y retirada por valla; TP anticipado. | Pendiente |
| LV 0.5 | Listas indirectas y presupuesto GPU, pruebas en escenas heterogéneas y entidades gigantes. | Pendiente |
| LV 1.0 | Promoción únicamente tras examen CINE, sin excepciones ocultas. | Pendiente |

## Examen de Linterna
1. Geometría: mismo conjunto ordenado de rangos respecto al frustum plano para rotaciones y traslaciones, incluyendo titan cruzando el borde, cámara dentro, lente variable, proyección inválida, animación de límite desconocido. Comprobar todos los estados conservadores.
2. Prueba sintética 0.1: 128 hojas (64 fuera, 64 completamente dentro), tres pruebas jerárquicas (raíz, dos hijos) frente a 128 planas, mismo resultado. 97,66% menos consultas SOLO en ese banco sintético, no en toda la escena ni en FPS. Giro de 360 muestras coincide con lista plana.
3. Oclusión: objeto fino, ranura, cristal, partículas, movimiento, apertura de puerta, fractura, luces fuera de pantalla, reflejos y sombras. Nunca faltar pixel válido por descartar una celda. Comparar A/B contra PLUSD_SCENE_UNCULLED y estado flat, con mismo encuadre, 720p/1080p, sin alterar exposición.
4. Temporales: giro lento/rápido, recorrido de estación, tren TP, manos S17, encuentro, puerto/titán. No estelas, desapariciones falsas, zombis congelados, salto de cámara o caída de iluminación.
5. Recursos: contar nodos visitados/candidatos/recuperados/retirados, índices/draws emitidos, ms CPU y GPU, RAM/VRAM máximas, bytes leídos por SSD y fallos de residencia. El porcentaje de nodos no es el porcentaje de FPS.
6. Rendimiento: A/B alternado 3x3600 intervalos tras 120 calientes en RTX 3060 a 1080p; C06 (p95<=16,67 ms; p99<=20 ms; sin regresión); objetivo estricto 60 FPS y diez minutos variados. Registrar diferencias y no promocionar si los costes superan el beneficio.
7. Compatibilidad: fallback plano/unculled, proyección de luz independiente, no uso de RT propietario obligatorio. AMD futuro solo al verificar hardware.

## Alcance comprobado hoy
El primer nivel trabaja con rangos ya residentes: no prepara streaming, no emite aún rayos de oclusión ni garantiza reducción de triángulos frente al frustum plano. Evita recorrer hojas cuando un padre completamente dentro o fuera permite decidir como bloque. El test diagonal anterior y las pruebas de 360 giros son oráculos de la selección, no certificación visual. El usuario aprobó la interpretación en la maqueta, no todavía el algoritmo final en producción.


## Validación física LV 0.1 (RTX 3060, 29 dic)
Piloto A/B/B/A de 240 intervalos tras 120 de calentamiento en 1920x1080, sin captura ni capa de validación durante medición; emisión CINE=0 y GI adaptativa=0 para aislar selección. No es la prueba de promoción de 3600 intervalos.
| Escena | FPS plano / LV1 | p95 plano / LV1 (ms) | Intervalos fuera de 60 Hz |
|---|---|---|---|
| S17 | 103,73;111,70 / 108,74;111,95 | 11,668;11,058 / 10,979;10,734 | 2/480 / 1/480 |
| Encuentro con lluvia | 70,10;68,23 / 63,04;63,63 | 16,806;17,562 / 18,153;17,825 | 56/480 / 151/480 |
Capturas independientes con validación (24 frames): S17 720p y 1080p, 100% de píxeles RGB idénticos, diferencia máxima 0/255, sin VUID ni errores de validación registrados. C02 piloto aprobado; C06 fallido en encuentro. La regresión correlaciona con el mayor coste de escena y composición; no atribuir causalidad sin aislar el tiempo CPU y la carga GPU.
Evidencias: No incluye/GI-Adaptativo-01/LV-01-GPU (logs y PNG, hash binario).

## LV 0.1.1: admisión antes de invertir
Modo PLUSD_VECTOR_LANTERN=2, separado del modo 1: sólo malla estable según contrato existente, mínimo 32 rangos y al menos 87,5% acotados; grupos terminales de hasta 8 rangos reducen nodos y recorren plano si la cobertura es parcial. Modo 0 sigue intacto, sin jerarquía, y 1 sigue disponible. Las sombras, reflejos planares y mallas con ventana explícita conservan sus caminos propios. PLUSD_VECTOR_STATS habilita diagnóstico puntual de nodos admitidos, no usar durante benchmark. Pruebas de 360 giros para ambos tamaños, igualdad con plano, rechazo de grupos completos y fallback por malla pequeña/dinámica. Criterios son hipótesis de coste, ajustables únicamente con evidencia.


### Piloto físico LV 0.1.1
Mismo método A/B/B/A (0/2/2/0), 240 intervalos, 1080p:
| Escena | FPS plano / LV2 | p95 plano / LV2 (ms) | Intervalos fuera de 60 Hz |
|---|---|---|---|
| Encuentro | 73,47;65,08 / 64,04;64,75 | 16,652;16,972 / 17,870;17,248 | 57/480 / 97/480 |
| S17 | 107,11;110,18 / 107,57;112,09 | 10,751;11,135 / 10,716;10,871 | 0/480 / 0/480 |
S17 1080p captura modo 2 vs plano del banco previo: 100% RGB idéntico, diferencia máxima 0/255. Diagnóstico separado: S17 una jerarquía de 225 rangos/63 nodos; encuentro una de 295/127 y doce construcciones de 51/15 en 24 frames. Material estático no es equivalente a persistencia de la geometría. Variable de ambiente 2 aún no promovida; variabilidad del control requiere ensayo controlado más largo. Evidencia LV-011-GPU.

## LV 0.1.2: contrato de ciclo de vida
Modo 3 (optativo): mínimo 128 rangos, todos acotados, contrato de malla estática y primera residencia identificada por ID de capa; si reemplaza capa existente, vuelve a ruta plana sin formar jerarquía. La capa temporal puede volver a ser candidata al crear una nueva residencia, pero no reconstruir en cada actualización. 43 pruebas de backend y Clippy del binario; prueba de regresión fuerza rechazo de 51 rangos y de capa reemplazada. Modo 0/1/2 preservados. No confundir primer alta con garantía de persistencia indefinida: verificar con diagnóstico y medir antes de promoción.


### Piloto físico LV 0.1.2
Encuentro a 1080p, 0/3/3/0, 240 intervalos: FPS 68,28;72,25 / 69,90;63,20; p95 17,584;16,766 / 17,337;17,854 ms; sobre 60 Hz 56/480 / 118/480. Diagnóstico 24 frames: una sola jerarquía de 295 rangos/127 nodos en lugar de la principal más las doce construcciones repetidas observadas en modo 2; sin VUID ni error de validación en el registro. Se confirmó la reducción de reconstrucciones, no una mejora robusta en FPS. 159/159 binario, 43/43 backend, Clippy binario aprobado. Evidencia LV-012-GPU.
Decisión: amarillo; mantener modo 0 como estándar. No insistir en el tamaño de hoja sin instrumentar trabajo real. Siguiente fase: medir visitas/consultas y rangos por pase sin sincronización GPU; agrupar por localidad espacial de origen preservando orden; diseñar un recuperador que ahorre draw/triángulos ocultos mediante profundidad y haz conservador, además de ahorrar CPU. A/B con recorrido idéntico y GPU estable antes de promoción.


## LV 0.1.3: medición causal y recuperación óptica comprobable
PLUSD_VECTOR_TRACE=1 agrega contadores sólo al pase de color primario (incluye su prepass si existe); no sincroniza ni lee GPU, registra cada 120 pases y al destruir pipeline. No habilitar en benchmark de FPS. Resultados primer bloque de 120 pases (modo 0 frente a modo 3, mismo binario 1080p):
| Escena | Consultas 0 / 3 | Índices enviados 0 / 3 | Llamadas directas 0 / 3 | Selección CPU ms/pase 0 / 3 |
|---|---|---|---|---|
| S17 | 55800 / 2040 | 25036200 / 25036200 | 960 / 960 | 0,017722 / 0,001473 |
| Encuentro | 91200 / 117100 | 33114744 / 33114744 | 3600 / 3600 | 0,026528 / 0,037605 |
Segundo bloque reproduce el comportamiento. S17 96,34% menos consultas reales de selección, pero sólo ahorra ~0,016 ms CPU por pase. Encuentro 28,40% más consultas; ~0,011 ms extra medidos, no explica por sí solo la variación anterior de FPS. Índices y llamadas exactamente idénticos; no reducción de carga GPU atribuible a jerarquía residente. Evidencia LV-Trace-01.
Primer oráculo de haces en GPU/VULKAN/plusd-vulkan/src/vector_occlusion.rs: certifica cubo opaco cerrado con 12 triángulos, seis caras completas, orientación y materiales 9/436; rechaza huecos/duplicados/translucencia. Contrae bloqueador, expande caja objetivo; ocho rayos deben atravesar el MISMO sólido antes del objetivo. Por convexidad todos los puntos del volumen objetivo quedan cubiertos. Rechaza corte near, cámara dentro, borde, intersección e inválidos. Dos pruebas adicionales pasan (45 backend); Clippy binario limpio. Este oráculo todavía no participa en el renderer, por lo que no se declara oclusión real de la cámara general.
Siguiente unidad: integrar candidatos de bloqueadores certificados en un banco controlado, con límite de pruebas, exclusión de entidades dinámicas y estado de sombras intacto. A/B pixel exacto e índices realmente menores, comparar costo total con LV 0.1.2; si falla, no promover.


## LV 0.1.4 — memoria, autoridad y ejecución: herencia de tres proyectos de Eddi
Estudiados TELAR 3D (HEAD cdc82ea, docs/ARRANQUE-GPU.md, PRESION-INDIRECTA.md, COMPUTE-REUTILIZABLE.md), SUPER GRAFO (docs/GRUPOS-IMPACTO.md y README), BMO-X2_R (OSOO-REGLAS-HEREDADAS.md). Heredar las ideas, no las cifras ni permisos.
- SUPER GRAFO: grupo por dependencia, identidad de consumidor y origen, huellas, marca desactualizada sólo donde cambia la causa. En LV la unidad es residencia de malla, no archivo; un reemplazo obtiene ID generacional irrepetible y no reutiliza su selección anterior. Cambio de cámara invalida sólo la selección alcanzada; una malla ajena no recibe la versión de otro golpe.
- OSOO: autoridad CPU de identidad, validez y capacidad; política de ruta, no autoridad de dispositivo. Semáforo estricto: faltan datos => ruta conservadora; verificar rechazo de versión obsoleta, límites y reservados. No importar código de kernel ni reclamar privilegios.
- TELAR: propietario de recursos y plan asíncrono en CPU, validación de encabezado y cantidades indirectas residentes decididas en GPU, sin descargar resultados para decidir cada trabajo. TELAR documentó 1,821→0,133ms grabación host en su banco compute y ~14% ahorro cálculo de presión indirecta; esas cifras no son de PlusD, ni mejoras de FPS.
- PlusD: LVH1 host v1 (12 u32, 48 B): firma, versión, tamaño, flags de inmutabilidad, ID generación lo/hi, índices, hojas, nodos, capacidad de salida, dos reservados cero. Validación contra metadatos actuales exactos, recuentos triangulares, límites estructurales y generación no cero. No subir este encabezado a GPU aún. El contrato de GPU requerirá validar tamaño real, epoch de recursos y versión, publicar argumentos acotados y barreras compute->indirect; rechazo deja trabajo cero o fallback explícito del host ya admitido, no escena vacía silenciosa.
- PLUSD_VECTOR_LANTERN=4 usa admisión de 3, clave exacta de las 16 palabras float de cámara (sin hash ambiguo), caché de rangos por malla y Arc sólo cuando se comparte; invalida cámara en cambio de una palabra o no finita. Prepass/color pueden reutilizar la misma decisión. Si las consultas jerárquicas superan el coste proxy plano medido, suspender jerarquía 32 claves distintas y reexaminar; las rutas siguen exactas. La cuenta de consultas es un proxy, no ciclos hardware. No autorizar caché por proximidad de cámara ni por intuición.
- Próxima fase LV 0.2: grafo de celdas/residencias con dependencias locales y versiones de bloqueadores, invalidación por golpe y restauración por barrera, colas indirectas Vulkan. La CPU envía cabecera/pose/ediciones; la GPU decide cantidades de trabajo en buffers residentes. No sincronizar para leer counts por frame. Los pases separados de sombra, espejo, transmisión, transporte de luz y física tienen sus propios contratos.

### Prueba física LVH1 0.1.4 (RTX 3060)
Mismo binario, 1080p, primeros y segundos bloques 120 pases de color; trace no mide FPS.
| Banco | Consultas 0 / 4 (bloque 1; bloque 2) | Reusos modo 4 | CPU selección ms/pase modo 0 / 4 |
|---|---|---|---|
| S17 | 55800/1801;55800/1800 | 239;240 | 0,017383/0,001502; 0,017682/0,001519 |
| Encuentro | 91200/34476;91200/20400 | 193;240 | 0,026266/0,009431; 0,026745/0,004497 |
Índices y draw calls coinciden en ambos bloques de ambas escenas; p95 y FPS se miden aparte. Encuentro evita 62,20% y 77,63% consultas; la política plana amortiza el árbol costoso, y comparte entre prepass/color y cámara exacta. S17 conserva el beneficio anterior (96,77%). Captura S17 1080p independiente modo 0/4 100% RGB idéntico, max 0, registro validación sin VUID/error.
Piloto rendimiento encuentro 0/4/4/0 240 intervalos tras 120 calientes: FPS 64,47;67,84 / 64,86;71,85; p95 17,377;17,255 / 17,613;17,045 ms; sobre 60Hz 97/480 / 78/480. Variabilidad alta, no cumplir C06 y no promover. 47 backend tests y Clippy binario limpios. Evidencia LV-014-Trace. El procedimiento responde exclusivamente a selección CPU; ninguna descarga ni envío de índices evitado por LVH1 todavía. No afirmar actualización de grafo por golpe en GPU hasta implementar versiones de dependencias residentes y prueba óptica.


## LV-GPU 0.1 (LV 0.1.5): GPU decide el siguiente trabajo
Sonda física independiente de render, `vulkan-probe --lv-gpu`, sin ventana y con `PLUSD_VK_VALIDATION=1` y `VK_LAYER_VALIDATE_SYNC=1`. No se activa en juego. Shader SPIR-V validado para Vulkan 1.1, no requiere extensión de marca. Calcula visibilidad en GPU y escribe cinco u32 por `VkDrawIndexedIndirectCommand` en la posición original del grupo (rechazo = cero índices). Compila tres fases del mismo lote: productor por grupo, publicador de argumentos `VkDispatchIndirectCommand` (X=ceil(visibles/64), Y/Z=1), consumidor indirecto que procesa sólo la lista compactada. La compactación utiliza atómicos, por lo que su orden no se usa para el dibujo; las ranuras de dibujo sí conservan orden. Barreras explícitas transfer->compute, compute->compute, compute->indirect. No lectura de GPU entre fases, ni decisión host de grupos. CPU prepara cabecera/atlas y comandos y entrega a cola, proporciona cámara; sólo realiza espera/lectura al final con propósito diagnóstico.
- Contrato 12 palabras LVH1, 128 grupos, atlas 6144 B (128 x 48), cabecera 48 B, salida 3104 B ((8+6*128)*4); límites de shader 128..4096, valida longitudes reales, firma, versión, generación, flags/reservados, triángulos y capacidad. Cabecera inválida produce cero trabajo, paquete inválido limpia las ranuras y publica estado 2. Conservar fallback al integrar renderer; no apagar escena real por rechazo silencioso.
- RTX 3060, Vulkan 1.4.341, driver 2559967232, cola 0: misma cabecera/atlas alojados una vez, tres cámaras con 64/64/0 grupos; 192/192/0 índices consumidos en la segunda fase indirecta; las 128 ranuras de dibujo se comprobaron exactas cada vez, lista compacta coincide. Generación obsoleta, encabezado truncado y rango fuera de capacidad rechazados. Exit 0, sin mensajes de error/validación registrados. 47 pruebas backend, Clippy del probe y SPIR-V val. Registro `No incluye/GI-Adaptativo-01/LV-GPU-Probe-01/probe.log`.
- Alcance: todavía no ejecuta draw indirect de mundo, no oculta geometría tras pared ni certifica residencia física exclusiva VRAM; memoria coherente GPU accesible del backend, sin subir atlas entre consultas. El banco usa command buffers grabados por consulta y espera únicamente al final diagnóstico. Próxima conexión: dibujo indirecto controlado con fallback, prueba de imagen y coste. Después, caché de comandos y buffers por frame en vuelo, generación de dependencias por golpe y oclusión óptica certificada. No afirmar GPU autónoma completa ni mejora FPS.


## LV-GPU 0.2 (LV 0.1.6): dibujo indirecto real en PlusD
PLUSD_VECTOR_LANTERN=5: opt-in, sólo geometría estática opaca de primera residencia con 128..4096 rangos completamente acotados, cobertura triangular contigua y validación de índices. Cabecera LVH1 y atlas de rangos subidos una vez al crear malla, una reserva por malla; si no admite o falla creación, fallback LVH1 CPU adaptativa, no dejar malla sin dibujar. Fase compute antes de los pases, argumentos indirectos residentes; el prepass/color consume las mismas ranuras, no lee resultados. Sombra, reflexiones planares, mallas dinámicas/ventana de índices y eyes conservan ruta independiente. El dispositivo habilita multiDrawIndirect sólo si el perfil lo anuncia y se solicita LV5; máximo count del dispositivo, si no hay multi-draw partir en llamadas de un slot, si no hay compute no preparar. No cambio default.
- GPU decide visibilidad de cajas frustum (todavía NO oclusión detrás de muro); produce slots ordenados con count=0 para descartados. El pipeline llama `vkCmdDrawIndexedIndirect` por rangos de slots, sin reordenar; RTX3060 en banco usa una llamada por pasada y malla. Validación CPU de atlas antes de crear, guardián GPU contra longitudes/identidad y rangos. Cabecera inválida jamás entra en el renderer normal; falta validar fallback por rechazo GPU imprevisto en producción. No se reclama seguridad de shaders arbitrarios.
- Diagnóstico PLUSD_VECTOR_GPU_READBACK=1 agrega barrera HOST sólo para prueba y espera/lectura una vez al salir. Reconstruye y compara rangos completos, ordenados, con oráculo CPU de la misma cámara (bits reales) y rechaza diferencia. PLUSD_VECTOR_TRACE conserva la ruta CPU e impide activar LV5; medición de FPS sin ambos diagnósticos.
- S17: 225/225 grupos y 86.400 índices, un multi-draw por pasada; 720p y 1080p 100% RGB idéntica, máx 0, sin errores VUID/sync registrados. Encuentro: 295 grupos, 276 visibles/105.924 de 113.220 índices al cuadro 24, 274 visibles/105.156 índices al 120 y 240, rangos CPU exactamente iguales; 21 grupos rechazados en las últimas cámaras. No significa ahorro de geometría frente al frustum CPU, que descartaba los mismos índices. La primera comparación de píxeles en encuentro fue 93,42% exacto pero baseline 0/0 repetido sólo 90,19% y máximo 182; 5/5 89,85%. Cambio temporal de escena impide atribuir diferencias al selector; no aprobar C02 dinámico sin banco determinista de luces/poses.
- A/B/B/A 1080p 240 intervalos tras 120 warmup, sin diagnóstico ni captura: encuentro plano 71,59;64,95 FPS vs GPU68,64;64,38; p95 17,101;17,024 vs16,965;17,590ms; fuera 62/480 vs94/480. S17 plano112,01;111,55 vs GPU110,79;108,80; p95 10,838;11,205 vs11,067;11,121; fuera0/480 vs1/480. Variabilidad y coste adicional GPU/ranuras: no promoción C06 ni afirmar mejora FPS/carga. 
- Regla siguiente heredada de TELAR: memoria de cámara/generación dentro de GPU. Un decisor residente compara llave exacta, cuando no cambia publica despacho cero y conserva argumentos anteriores; cuando cambia invalida/reconstruye sólo recursos afectados. No depender de CPU que lea decisión, y verificar cortes/golpes/cambios de lente. Después, compactación conservadora u oclusión certificada. Evidencia No incluye/GI-Adaptativo-01/LV-GPU-Draw-01.


## LV-GPU 0.3 (LV 0.1.7): memoria de selección en el dispositivo
Modo 6, optativo. No es compilación ni caché de shaders. La CPU prepara una vez el atlas y la cabecera, la GPU conserva su decisión de geometría/dibujo hasta que cambie su causa. Las mismas 16 palabras de cámara, generación lo/hi y capacidad forman llave exacta. Hay 28 palabras adicionales (112 B) por malla residente: productor indirecto, válido/reuso, contadores de reconstrucciones/reusos, cámara y generación/capacidad. El decisor GPU (una invocación efectiva) precede al productor. Si llave válida coincide, publica X=0 para selección, conserva las ranuras de dibujo y cantidad; el finalizador reconoce reuso. Si cambia, reinicia cabecera mutable y cada trabajador escribe explícitamente su ranura (incluidos ceros), publica cantidades; finalización marca válido sólo después de admisión. Una generación incorrecta elimina los argumentos activos y obliga a reconstruir en la próxima válida. Despacho indirecto GPU->GPU, barrera compute/indirect y anterior lectura indirecta->compute; no host readback en el juego normal. Modo 5 conserva ruta anterior de llenado/selección.
- Sonda RTX3060: 3 cámaras forward/right/reverse (64/64/0), 3 repeticiones con cero grupos productores, 4 reconstrucciones en total incluida recuperación después de negar generación obsoleta; reuso nunca recuperó argumentos obsoletos. SPIR-V y validación presentes, sin avisos registrados. Evidencia LV-GPU-Memory-01/probe.log.
- En PlusD real, S17 240 fotogramas: 240 comprobaciones, 1 reconstrucción, 239 reusos (99,58% menos invocaciones de productor respecto a recalcular 240 veces en el mismo banco); encuentro 47 reconstrucciones y 193 reusos de 240 (80,42%), 295/274 grupos finales y 105.156 índices; ambos oráculos CPU exactos. No son porcentajes de GPU total ni FPS. S17 a 720 y 1080p RGB 100% idéntico, diferencia máxima 0. Sin VUID ni errores sync observados, sólo lectura al final diagnóstica.
- Piloto A/B/B/A 1080p, 240 intervalos después de 120 calientes, sin lectura/captura: encuentro 64,21;71,84 plano vs 69,31;66,02 LV6 FPS; p95 17,221;16,902 / 17,297;17,494 ms; sobre 60Hz 85/480 / 98/480. S17 plano 110,07;110,87 vs 108,98;111,02; p95 11,042;10,718 / 11,328;10,907; 0/480 / 1/480 sobre presupuesto. Sin mejora robusta FPS, C06 no aprobado. 
- Siguiente: resolver la brecha entre slots de dibujo y trabajo útil. El GPU finalizador fusiona rangos contiguos manteniendo orden; si dispositivo habilita drawIndirectCount y multidraw, el propio count limita comandos ejecutados, no sólo slots con cero índices. Si no, fallback LV6. A/B exacto y prueba de coste con datos iguales, luego oclusión conservadora y dependencias de mundo/fractura por generación. No afirmar que una caída FPS se deba a una técnica sin medidores causales.

## Plan maestro activo
[PLAN-LV-GPU.md](PLAN-LV-GPU.md) fija las fases, responsables y puertas hasta LV 1.0; aplicar de forma incremental sin promoción prematura.


## LV-GPU 0.4 (LV 0.1.8): compactación real de comandos
PLUSD_VECTOR_LANTERN=7 activa finalizador que fusiona rangos contiguos en GPU en orden original; escritura in-place sólo a posiciones <= origen, borra cola, publica count residente en palabra 7. Nuevo consumidor de sonda lee únicamente comandos compactados, no índices de lista de grupos. El selector sigue validando LVH1, clave residente distingue protocolo compacto. En Vulkan se consulta y habilita drawIndirectCount si perfil Vulkan >=1.2, feature y multiDrawIndirect disponibles, count máximo cubre slots; `vkCmdDrawIndexedIndirectCount` lee count y comandos en el mismo buffer con offsets separados. Si no cumple, LV6 fallback. No cambiar default, no readback normal.
- Sonda RTX 3060: 64 grupos adyacentes -> 1 comando y 64 separados -> 64; índices intactos, cámara repetida, giro, reversa, rechazo generación/rangos. Exit0 validación sin avisos observados.
- PlusD real a 240 frames: S17 225 slots -> **1 comando real**, 86.400 índices igual al plano; encuentro 295 slots -> **14 comandos**, 274 grupos visibles/105.156 índices; coincide exactamente con CPU. CPU sólo envía una llamada indirectCount por malla/pase; GPU limita cantidad. Reusos S17 239/240 y encuentro 193/240. S17 720/1080 100% RGB exacto max0; sin VUID ni errores sync registrados. 159+48=207 pruebas, Clippy y compatibilidad sin preview limpia. Evidencia No incluye/GI-Adaptativo-01/LV-GPU-Compact-01.
- A/B/B/A 1080p, 240 intervalos por toma: S17 plano109,66;107,35 vs LV7 112,55;110,74 FPS; p95 11,344;11,846 vs10,848;11,060ms; fuera2/480 vs0/480. Encuentro plano62,30;72,06 vs LV7 62,41;62,69; p95 18,024;16,955 vs18,003;18,085; fuera137/480 vs244/480. Variabilidad y C06 no aprobada, no promover. La reducción de slots no equivale a reducción de geometría frente al plano CPU ni FPS universal.
- Siguiente 0.5: atlas espacial jerárquico construido una vez, grupos hijos conservadores, pruebas de padre GPU antes de hojas; mantener slots de origen para el finalizador 0.4. Luego 0.6 oclusión óptica para ahorrar de verdad geometría oculta por paredes. Seguir PLAN-LV-GPU.md.
