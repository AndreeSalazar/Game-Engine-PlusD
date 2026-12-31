# PlusD - matriz de madurez y rendimiento (80 requisitos)

Fecha: 31/12/2026. Autor: Eddi Andreé Salazar Matos.
Alfa avanzada; objetivo: vertical slice propia, estable y fluida.
Conserva el [roadmap](ROADMAP-MOTOR-JUEGO.md), [ley de ingeniería](LEY-DE-INGENIERIA-PLUSD.md)
y [madurez](MADUREZ-PLUSD.md). Esta matriz detalla criterios, no inventa hitos completos.

**P** = piloto o prueba parcial disponible; **A** = auditoría/aplicación pendiente.
La marca P no significa certificación en el juego ni hardware universal.
Cada requisito se cierra con comando, versión, configuración, datos y evidencia de
resultado; no se cambia a verde por un número máximo de FPS. No añadir técnicas
si el mismo resultado se logra con menos coste, complejidad o riesgo.

## E01. MASTER CPU, perfiles y telemetría (10)
Dueño: host, instrumentación; [P01](MASTER-CPU-P01.md), [P02](MASTER-CPU-TELEMETRIA-P02.md).
| ID | Estado | Requisito y prueba de cierre |
|---|---|---|
| 01 | P | Topología visible al proceso, CPU híbrida/SMT: contrastar 4/6/8+ núcleos físicos y afinidad real, no confundir hilos con núcleos. |
| 02 | P | Compatibilidad/Estándar/Entusiasta/Laboratorio independientes del preset gráfico; tabla de selección y opt-in, fallback sin datos. |
| 03 | P | Reserva mínima de dos lógicos cuando sea posible, trabajo serial en máquinas pequeñas, ninguna afinidad global ni prioridades realtime. |
| 04 | P | Presupuesto por objetivo de cuadro, no FPS instantáneo; 60/75/120/144 Hz y recuperación por histéresis. |
| 05 | P | Ventana de 120 muestras correlacionadas y percentil p50/p95/p99/máximo; descartar huecos/repeticiones, causa desconocida si faltan datos. |
| 06 | A | Medir CPU crítica, tiempo de cada worker y espera de fences por separado; comparar contra CPU por hilo, no solo global. |
| 07 | A | Conectar timestamps GPU de cada cuadro a la medición, sin esperar por lectura de query; separar CPU/GPU y tiempos solapados. |
| 08 | P | RAM: working set, memoria privada comprometida, presión/picos; techo sin reservar; repetir en arranque, recorrido y carga larga. |
| 09 | P | VRAM dedicada/compartida y presupuesto dinámico por heap; UMA sin doble conteo; conectar política a admisión real. |
| 10 | A | Registrar evidencia bajo carga estable y cambiante, no inferir latencia de entrada desde el tiempo de cuadro. |
Puerta: P01, P02 real, tres repeticiones, sin cambios de drivers; p95/p99 por escena.

## E02. Planificador y kernels CPU (10)
Dueño: host/atlas/loading, [despacho](MASTER-CPU-DESPACHO-01.md),
[regla CPU](CPU-KERNEL-RULE.md).
| ID | Estado | Requisito y prueba de cierre |
|---|---|---|
| 11 | P | Cola acotada; prioridad publicación/carga urgente/detalle/especulación; la crítica nunca espera al pool. |
| 12 | P | Workers persistentes durmientes; comparar consumidor atlas existente y eliminar pools duplicados antes de activar. |
| 13 | P | Ruta serial o paralela según coste medido y mejora prevista ≥10%; calibra lote real, no número fijo de entidades. |
| 14 | P | Presupuesto opcional temporal, sin sobrepasar admisión; probar saturación, devolución explícita y reintento. |
| 15 | P | Generaciones inválidas y cancelación de pendientes; resultados viejos no afectan la escena. |
| 16 | A | Cancelación cooperativa dentro de lotes, plazo, trabajo en vuelo y apagado acotado. |
| 17 | A | Dedupe en vuelo, publicación ordenada determinista, fallos de worker y equivalencia 1/N. |
| 18 | P | Datos contiguos, reutilización y lotes agrupados; contar asignaciones y memoria asociada. |
| 19 | P | NASM solo kernel crítico con A/B y comparación con Rust optimizado; fallback por ISA/ABI; no tocar GPU con ASM CPU. |
| 20 | A | Integrar un consumidor a la vez con baseline y p95/p99; no dejar que tareas opcionales bloqueen input/audio/render. |
Puerta: equivalencia de resultados, tiempos y memoria, cierre de ventanas vencidas y fallos.

## E03. Simulación, física y mundo activo (10)
Dueño: plusd-game/physics/visibility y host; el estado del juego lo provee GameLogic.
| ID | Estado | Requisito y prueba de cierre |
|---|---|---|
| 21 | P | S0 crítico a tick fijo y S1/S2/S3 opcionales a frecuencias adaptadas; S4 por evento/sector. |
| 22 | P | Promoción inmediata por proximidad futura o evento; democión con histéresis; ninguna decisión crítica depende solo de cámara. |
| 23 | A | Snapshots inmutables de entidades, ID estable, generación y transición sin pérdida de eventos. |
| 24 | A | Persistencia sectorial: población remota agregada sin crear una instancia por individuo; conservación de conteo/estado/semilla. |
| 25 | A | Rehidratación y expulsión reproducibles: ida/vuelta del jugador y carga/guardado sin duplicar elementos. |
| 26 | A | Separar IA/decisiones, animación, colisiones y tick físico; input/dano/misión independientes del detalle. |
| 27 | P | Broad-phase/culling y límites espaciales; medir escenas densas y casos fuera de campo; no duplicar GPU. |
| 28 | A | Presupuesto física por islas y contacto, resolver penetración estable y colisión crítica independiente de FPS. |
| 29 | A | Eventos/partículas secundarios persistentes donde tenga sentido; controlar frecuencia, acumulación y despedida. |
| 30 | P | Ensayo 100/1000/10000 sintéticos y posterior escena real; reportar población activa, visible, agregada y decisión efectiva. |
Puerta: resultados jugables equivalentes entre perfiles; escalado remoto no se confunde con millones de actores activos.

## E04. Animación y presentación (10)
Dueño: plusd-animation, plusd-audio, plusd-vfx, host y contratos genéricos.
| ID | Estado | Requisito y prueba de cierre |
|---|---|---|
| 31 | P | Poses artísticas 24 Hz y cámara/input/presentación a 60+ sin acoplar colisión a cadencia visual. |
| 32 | P | Director TRS, transiciones, capas y sockets: probar locomoción, giro, lateral, superposición y portación. |
| 33 | A | Conectar el director al consumidor actual conservando M36/M37 y sin regresión respecto a animación nativa validada. |
| 34 | A | Escalar frecuencia de poses y reutilizar paletas por distancia, preservando eventos/silhueta. |
| 35 | P | Sincronización VFX por eventos; curvas, sprites, trails y señales con límites por nivel. |
| 36 | A | Separar spawn/simulación/composición; aprovisionamiento reutilizable y reducción de overdraw, nunca borrar información jugable. |
| 37 | P | Preparación de materiales/volúmenes con Blender; validar exportación determinista, procedencia y formatos sin rutas privadas. |
| 38 | A | Audio: voces priorizadas, mezclado y streaming, buffers preasignados; cero underruns en sesión exigente. |
| 39 | A | Acústica y oclusión escalables, límites y accesibilidad; calidad audiovisual no se decide por el FPS máximo. |
| 40 | A | Cámara libre/seguimiento, resolución/ventana/pausa y handoff narrativo; verificar equivalencia por escena. |
Puerta: capturas reales, clips y eventos correctos, audio sin pérdida y p95/p99 de cada opción.

## E05. Loader, RAM, VRAM y almacenamiento (10)
Dueño: plusd-loading/assets, host, backend; [Loader](LOADING-06.md).
| ID | Estado | Requisito y prueba de cierre |
|---|---|---|
| 41 | P | Prioridad de activos por urgencia, uso próximo y trayectoria; evitar recargar datos ya residentes. |
| 42 | P | Separar lectura SSD, decodificación y carga Vulkan; tareas diferibles nunca esperan en render. |
| 43 | P | Reservas y generaciones, abortar precarga vieja y conservar activos en vuelo hasta fence. |
| 44 | A | Grafo de tipos completo (malla/textura/animación/audio/material), caché por contenido y dependencias. |
| 45 | A | Streaming de texturas/mips y formatos comprimidos por capacidad; audio en bloques, límite según RAM/VRAM. |
| 46 | P | Reutilizar buffers/listas, subasignar cuando medido; evitar copiar si el recurso residente puede ser referenciado con contrato. |
| 47 | A | Presión real y caída de presupuesto: rechazar admisión opcional, degradar por prioridad y desenlazar al retirarse; sin OOM. |
| 48 | A | Teletransporte/sector/entrada-salida y retorno, carga urgente, escena preparada antes del salto o fallback explícito. |
| 49 | A | Frío/caliente y SSD diferentes; lectura total, latencia, pico de RAM/VRAM, p99 de I/O y frame. |
| 50 | A | Prueba de carga extensa por 30 minutos y ciclo de varias zonas, ausencia de crecimiento sostenido y VUID. |
Puerta: L08-L10 y transiciones de escena reales, comparar hardware nominal y presión sin falsear mínima.

## E06. Vulkan nativo, raster y técnicas opcionales (10)
Dueño: backend Vulkan; [Raster](H1-RASTER-MAESTRO.md), [Software RT](SOFTWARE-RT.md),
[VRS](H4-VRS02.md), [RVS](H5-RVS09.md).
| ID | Estado | Requisito y prueba de cierre |
|---|---|---|
| 51 | P | Raster/PBR base, materiales coherentes, sombras, clima e iluminación; corregir reflejos del suelo con pruebas visuales. |
| 52 | P | Grafo de passes, sync2, layout/transiciones, fences y vida de recursos; redimensionar/minimizar/restaurar. |
| 53 | P | Instancing/indirect, frustum/occlusión, LOD y Linterna Vectorial; equivalencia de silueta e identidad. |
| 54 | P | Sombras, luces y reflejos por presupuesto/visibilidad real; medir tiempos, conservar efecto que aporta a escena. |
| 55 | P | VRS selectivo en zonas apropiadas, no en UI/siluetas/partes finas; validar fallback y máscaras. |
| 56 | P | RVS como opción experimental solo si realmente reduce coste sin empeorar calidad; no confundir con DLSS/FSR. |
| 57 | P | RT software selectivo, raster fallback y perfil CINE optativo; no prometer path tracing completo a 60 FPS. |
| 58 | A | Temporal complejo: agua/vidrio/humo, luces, movimiento/disoclusiones, ghosting y no confiar en una imagen fija. |
| 59 | A | Pipeline/cache y descriptor/VRAM accounting; medir compilación caliente/fría y evitar bloqueos por shader al jugar. |
| 60 | A | Revisión por GPU distintos fabricantes y baja VRAM, extensiones negociadas; fallback estable sin asumir NVIDIA. |
Puerta: matriz visual y medición por pass al objetivo definido, Vulkan cero errores de validación en casos ensayados.

## E07. Calidad y compatibilidad (10)
Dueño: QA y herramientas de perfilado; [cadencia](CADENCIA-VULKAN.md).
| ID | Estado | Requisito y prueba de cierre |
|---|---|---|
| 61 | P | Entornos reproducibles, compilación offline/locked, estructura, rustfmt y Clippy por target/crate aplicable. |
| 62 | A | Matriz de PC 4C/8 GB, 6C/16 GB, 8C/32 GB y GPU 2–4/6–8/12+ GiB reales, incluyendo UMA/AMD cuando disponibles. |
| 63 | P | Registro CPU/GPU/RAM/VRAM por proceso/heap, sensores con scope, unidad, fecha y configuración explícita. |
| 64 | A | Tres carreras A/B/A calentadas a igual resolución/calidad/escena; reportar medianas, dispersión y p95/p99. |
| 65 | A | Objetivo 60 FPS (16,67 ms p95) en estándar; no declarar requisito mínimo comercial sin ensayo real. |
| 66 | A | Objetivos 75/120/144 solo donde hardware y calidad lo permitan; no convertir FPS promedio en garantía. |
| 67 | A | 30 minutos de estrés representativo y recorrido jugable; no confundir test sintético con campaña. |
| 68 | A | Pruebas de persistencia/carga/pausa/input/ventana/audio, casos de datos inválidos y recuperación. |
| 69 | A | Regresión visual por imágenes y secuencias autorizadas; tolerancias específicas por efecto y estilo. |
| 70 | A | Matriz de bloqueos, errores, regresiones, instancias vivas y uso de recursos; guardar logs pequeños y trazables. |
Puerta: una versión candidata reproducible, sin regresiones graves conocidas; evidencia separada del README publicitario.

## E08. Distribución, API y mantenibilidad (10)
Dueño: host, manifiestos, documentación; [organización](ORGANIZACION.md).
| ID | Estado | Requisito y prueba de cierre |
|---|---|---|
| 71 | P | PlusD ofrece infraestructura; GameLogic externo controla personaje/reglas/historia. No hardcodear VOID WORLD en contratos comunes. |
| 72 | P | Fronteras de módulos por consumidor y recurso, Vulkan nativo prioritario, backend alternativo solo con contrato explícito. |
| 73 | A | API de host serializable/versionada y validada; migración/errores claros y compatibilidad de datos. |
| 74 | A | Ejecutable reproducible desde checkout limpio, assets de prueba versionados con licencia y rutas relativas. |
| 75 | A | Exportación de contenidos independiente, paquetes de demo, inventario y dependencias con hash. |
| 76 | A | Configuración por jugador, fallback de hardware, ajustes accesibles sin editar código; conservar presets. |
| 77 | A | Prueba de instalación limpia, reparación, guardado y rollback independiente de recursos en desarrollo. |
| 78 | P | SUPER GRAFO como apoyo de evidencia, mapeo, dependencias e historial sin duplicar fuentes ni sustituir tests. |
| 79 | A | Medición y logs optativos, no recopilar información privada innecesaria; producción sin instrumentación pesada. |
| 80 | A | Release candidata con notas de versión, limitaciones, evidencia de compatibilidad y aprobación de promoción local. |
Puerta: vertical slice distribuible, separada del código privado del juego, verificada en máquinas externas.

## Orden de aplicación

1. E01 P02: capturar trazas frescas y enlazarlas a las ventanas (no sumar percentiles).
2. E02: probar atlas/Loader y admisión con una sola cola/pool, 1/N determinista.
3. E03: snapshots/IDs y eventos persistentes, empezar por 100/1000, luego 10000;
   aumentar densidad solo cuando sí agrega jugabilidad.
4. E04 y E05: dirección/streaming integrados con regresión de arte, audio y transición.
5. E06: cerrar problemas visuales y reducir el coste por pass, preservar raster;
   RT/VRS/RVS de acuerdo con medición, no por moda.
6. E07 desde cada etapa; E08 solo tras vertical slice. No paralelizar por fuerza,
   no reservar toda VRAM ni llenar todos los hilos: el recurso libre es margen útil.
