# Game Engine PlusD

[Ley de ingeniería](docs/LEY-DE-INGENIERIA-PLUSD.md) · [Grafo de pases Vulkan](docs/GRAFO-VULKAN.md) · [Rendimiento y pruebas a 60 Hz](docs/CADENCIA-VULKAN.md) · [Mapa de carpetas](docs/ORGANIZACION.md)

![Logotipo de PlusD](assets/branding/plusd-logo.svg)

[Vulkan a 1080p con vóxeles opacos](docs/PROFUNDIDAD-VOXEL.md) documenta la profundidad previa, la selección de memoria de mallas y rayos, las pruebas comparativas y el modo jugable sin bordes.

**PlusD es un motor de juego y render en Rust para construir juegos propios.** Su objetivo gráfico prioritario es una ruta Vulkan nativa con ash, organizada en crates y preparada para crecer desde escenas pequeñas hasta una vertical slice de mundo abierto.

RAGE, Unreal Engine y otros juegos AAA sirven como inspiración visual y como referencia de técnicas documentadas públicamente. PlusD implementa sus propios sistemas. No depende de código interno de esos motores ni ejecuta el binario de un juego comercial bajo Vulkan.

**Auditor GPU 0.2:** [`plusd-gpu-audit`](docs/GPU-AUDIT-01.md) clasifica coste de pases y p95/p99 de consultas individuales optativas, conecta SUPER GRAFO. [RT-Baked híbrido](docs/RT-BAKED-01.md): política interior/exterior y colisión independiente probadas; lightmaps de cuatro triángulos y difusa fija RGBA16 comprobados en laboratorio; integración de descriptor/sector pendiente. [RT de relevancia artística](docs/RT-RELEVANCIA-ARTISTICA.md): Raster como base, RT selectivo donde mejora el arte, equilibrio por presupuesto y estabilidad; regla de diseño.

## Objetivo

Construir un motor modular que reciba escenas, assets y lógica de juego mediante formatos y APIs propios de PlusD; prepare los recursos de CPU y GPU; y dibuje una experiencia jugable con iluminación, materiales, animación, agua, atmósfera y streaming escalables.

La meta inicial no es “tener todos los gráficos de un AAA”. Es completar una escena jugable pequeña —casa, costa, muelle, protagonista y NPC— con controles, interacción, iluminación de día y noche, materiales coherentes y mediciones reproducibles. Ese corte da una base reutilizable para los juegos que se creen después.

### Objetivo de calidad cinematográfica para VOID WORLD

La dirección de arte se construye en Blender y PlusD ejecuta la experiencia en tiempo real. El objetivo de Andreé Salazar es una presentación cinematográfica coherente, manteniendo la identidad voxel, animación, físicas, sonido y control del jugador, sin pantallas de carga visibles cuando el streaming lo permita.

El [Examen CINE de PlusD](docs/EXAMEN-CINE-PLUSD.md) establece diez puertas medibles: luz física, conservación de detalle, estabilidad temporal, caminos trazados reales, vidrio/volumen, cadencia, recursos, variedad, portabilidad y promoción. Se toma inspiración de RenderMan y ReSTIR para estudiar muestreo, iluminación indirecta y reutilización de información válida; el motor conserva su implementación propia.

El modo estándar híbrido se conserva como base; Path Tracing adaptativo y Ultra son objetivos experimentales, no funcionalidades completas ya certificadas. A 1080p el objetivo estricto de 60 FPS exige 16,67 ms por fotograma y evidencia con la misma escena, resolución, configuración y hardware. **Ninguna optimización se promociona solo por subir el promedio de FPS: debe superar también la calidad visual, el examen temporal y el rendimiento sostenido.**

### Madurez hibrida (30 diciembre 2026)

[Plan por etapas H0-H7](docs/PLAN-MADUREZ-HIBRIDA.md): raster
cinematografico como base, software RT selectivo por contrato,
estabilidad temporal, rendimiento, residencia SSD/VRAM y demo jugable.
**graphics.world_lighting** y **--world-lighting raster|selective|classic**
separan transporte de iluminacion de calidad de superficie y resolucion.
Raster sigue siendo el valor por defecto; los experimentos CINE no se
activan automaticamente. No equivale a Path Tracing ni certificacion AAA.

## Estado de cierre: alfa avanzada (30 de diciembre de 2026)

**Corte de evidencia:** master f823281, Windows/Ryzen 5 5600X/RTX 3060 12 GB. Verde local significa contrato, pruebas y resultado reproducible dentro de un banco, no certificación del motor completo. Amarillo significa funcional o parcialmente implementado, con examen pendiente. El objetivo es una aventura 3D jugable; la beta no exige paridad AAA ni Path Tracing integral. H1/H2 revisados adicionalmente el 01/01/2027 contra MASTER 5880a68 ([evidencia y prioridades](docs/H1-H2-ESTADO-20270101.md)); el resto de la tabla conserva su corte histórico.

### Metas del motor (H0-H7)

| Etapa | Estado | Qué queda para cerrar |
| --- | --- | --- |
| H0 Arquitectura | 🟢 Verde local | Crates, Vulkan nativo, contratos y controles de compilación consolidados; conservar las fronteras y el historial de evidencia. |
| H1 Raster/PBR | 🟡 | **Actualizado 01/01:** agua/reflejos LVC, atlas húmedo de cuatro slots, vidrio/humo, residencia de luces al girar y sombras macro verificados en bancos; reflectancia metálica y balance de energía local corregidos en fuente, validados en carta PBR y geometría autorada (Runtime aún no instalado). Auditoría y reparación offline de gutters en seis mipmaps verificada; [contrato atlas/luz estática](docs/H1-ATLAS-GUTTERS-01.md). Cerrar carta completa, transiciones y prueba combinada 1080p. [Estado y próximos exámenes H1](docs/H1-H2-ESTADO-20270101.md#h1-rasterpbr). |
| H2 RT selectivo | 🟡 | **Actualizado 01/01:** BVH software y RT-LOD real (1208→68 triángulos RT, raster intacto), rayos secundarios optativos; transición RT→SSR estática y barrido sintético 1080p comprobado (laboratorio). Falta integración dinámica real, coste por material y BVH por sector/instancia. PT completo experimental. [Estado y próximos exámenes H2](docs/H1-H2-ESTADO-20270101.md#h2-rt-software-selectivo). |
| H3 Temporal | 🟡 | Reproyección, cambios de iluminación, lluvia, vidrio, humo, fractura y teletransporte en recorrido dinámico; comprobar ghosting, desoclusiones y bordes a 1080p. |
| H4 GPU/CPU | 🟡 | LV-GPU, referencias sin copias intermedias, VRS regional y kernels CPU comprobados localmente. Falta matriz C02/C03/C06 de cuatro bancos y resultados sostenidos. |
| H5 Loader/VRAM/SSD | 🟡 | Precarga de geometría y retiro por fence verificados; falta L08 por tipo, L09 transiciones y L10 carga extrema global. **Prioridad inmediata.** |
| H6 Cadencia y portabilidad | 🟡 | Prueba de 10 min sin caída en Encuentro; no alcanza el presupuesto estricto de 16,67 ms. Completar C06-S/U, 30 min de sesión, resize y hardware AMD/gama baja. |
| H7 Juego y distribución | ⚪ Pendiente | Misión original de 10–15 min, entrada, combate, resultados, reintento, guardado, recuperación, audio, HUD, opciones/accesibilidad, prueba externa y ZIP Windows limpio. |

Balance: 1 verde local, 6 amarillos, 1 pendiente de cierre. No es un porcentaje de producción ni una certificación global. Véase [plan H0-H7](docs/PLAN-MADUREZ-HIBRIDA.md) y [puerta beta P0-P8](docs/BETA.md).

### H1: examen maestro de raster/PBR

[32 controles de madurez H1](docs/H1-RASTER-MAESTRO.md): referencias tecnicas primarias de God of War 2018, RDR2 y superficies mojadas, con pruebas de materiales, iluminacion, reflejos, atmosfera, temporal y presupuesto. Carril separado del Loader, no certificacion AAA.

[Avance visual LVC del 31 de diciembre](docs/H1-VISUAL-LVC-31DIC.md): agua y reflejos adaptativos, carta PBR humeda, vidrio con agua y luces dinamicas; evidencia y puertas pendientes. Resistencia al final.

[RT-LOD optativo 0.1/0.2](docs/RT-LOD.md): proxy de interseccion certificado y presupuesto de rayos secundarios por huella, pruebas RTX 3060 y limites. No sustituye Raster ni certifica RT global.

[Director de luz espacial 0.1](docs/DIRECTOR-LUZ-ESPACIAL.md): seleccion optativa hasta 8 luces relevantes de pool 256, evidencia Vulkan y futuras puertas de luces/sombras.

[RT-SSR gradual 0.1](docs/RT-SSR-TRANSICION.md): piloto optativo de entrega residual de reflejos de suelo, y limpieza transaccional del slot BVH.

[Luces agrupadas 0.2](docs/LUCES-AGRUPADAS-PILOTO.md): indice espacial y SSBO optativo para iluminacion directa por superficie; 12 fuentes demostradas en RTX 3060, fallback ocho fuera de ventana; otros pases conservan ocho.

[Residencia de luces](docs/DIRECTOR-LUZ-RESIDENCIA.md): conserva el banco entero cuando cabe, giros y pase directo verificados.

[M41 presentacion artistica](docs/M41-PRESENTACION-ARTISTICA.md): cadencia optativa de cuerpo, quietud dramatica y contorno NPR; banco Blender separado.

[Sombras macro 0.1](docs/SOMBRAS-MACRO-01.md): alcance optativo 4096 m, sombra de panel a 900 m, conserva default 800 m. No certifica escala 180 km.

[Vidrio 0.3 y humo](docs/GLASS-SMOKE-PANE.md): capa HDR posterior refractada, smoke frontal intacto, contribucion planar conservada. Prueba corta de 252 cuadros.

### Loader 0.2.2: qué falta terminar

| Ley | Estado | Evidencia / cierre |
| --- | --- | --- |
| L01-L05 | 🟢 Pilotos | Corredor predictivo, workers, staging, prioridades, cancelación y supresión de relecturas: 12/12 aciertos y 14→10 solicitudes. [Evidencia](docs/LOADING-02.md). |
| L06 | 🟢 Piloto | Upload anticipado, activación en el umbral original y límite de staging oculto. [Evidencia](docs/LOADING-03.md). |
| L07 | 🟢 Piloto | Guardian de heap, reversa, reentrada, retiros por fence. 16/16 activaciones, 1.974 muestras de heap sin exceso reportado. [Evidencia](docs/LOADING-04.md). |
| L08 | 🟡 Parcial | Grafo de assets y ondas tipadas; faltan lectura/decodificación real por bloques de texturas, audio y animación, reserva de memoria descomprimida, invalidación y activación conjunta. [Evidencia](docs/LOADING-06.md). |
| L09 | ⚪ Pendiente | Transiciones y TP multiescena, conservar física, control, audio y estado narrativo; reusar recursos sin duplicar ni liberar en vuelo. |
| L10 | 🟡 Piloto, examen global pendiente | 19/19 plazos simultáneos, máximo 17,291/17,561 ms frente a 125,935/74,395 ms de staging simple; 62,36 MiB de payload oculto estimado. Falta SSD frío/caliente, contenido heterogéneo e hardware real de gama baja. [Evidencia](docs/LOADING-05.md). |

El objetivo "sin pantallas de carga" debe probarse con movimiento, tren, puerto, teleport y regreso, no sólo por tiempo hasta el primer cuadro. No saturar memoria deliberadamente ni confundir bytes fuente con consumo real de RAM/VRAM.

### Orden de cierre del motor y frontera GameLogic

[Roadmap E01–E08](docs/ROADMAP-MOTOR-JUEGO.md): mecanismos genéricos, MASTER CPU, simulación, animación, Loader, Vulkan, portabilidad y empaquetado. Priorizar E01; la historia y reglas de cada juego viven fuera del motor.

### MASTER CPU: estándar de hardware y simulación adaptativa

[Contrato MASTER CPU 0.2](docs/MASTER-CPU-ESTANDAR.md): encuesta Steam, perfiles independientes, 32 leyes y siete exámenes. Política adaptativa en diseño; P02 tiene una medición corta real, no certificar aún.

**MCPU-P02.1, 31/12/2026 — RTX 3060 12 GiB, Ryzen 5600X 6C/12T, RAM visible 15,93 GiB.** AXIOM M01, 1080p raster/high, 1800 cuadros sin límite en 18,681 s (96,36 FPS medio), exit 0; no VUID observado. Siete muestras estables:

| Recurso | Medición real | Estado / límite |
|---|---|---|
| RAM física del proceso | 290,38 MiB; pico 432,35 MiB | Verde local; persistencia de 30 min pendiente |
| Memoria privada comprometida | 481,33 MiB; máximo muestreado 564,79 MiB | Verde local, bajo objetivo estándar 4 GiB |
| VRAM dedicada del proceso | 242,12 MiB; máximo muestreado 247,65 MiB | Verde local; comparar presupuesto dinámico de heap |
| GPU compartida del proceso | 21,88 MiB | Verde local; no sumar con RAM a ciegas |
| CPU del proceso | 2,19% medio; hilo más activo 21,51–28,92% de un lógico | Verde local; perfilar tareas y camino crítico |
| GPU | Global 80–88%; motor WDDM del PID 74,86–82,40% | Amarillo; medir tiempos GPU por pase |
| Cadencia | 96,36 FPS promedio en banco corto | Amarillo global: p95/p99 y 30 min pendientes |

No sumar RAM privada/física ni GPU compartida. La memoria GPU nominal no equivale al presupuesto válido. [Método, fuentes de contadores, límites, prioridades y estado P01–P07](docs/MASTER-CPU-MEDICION-01.md).

**M36**: cuatro gestos contextuales, ondas y cámara descritos en [contrato M36](docs/M36-GESTOS.md), 192 pruebas de aplicación y 83 de backend informadas en su evidencia. M35 director nativo sigue separado hasta cerrar regresión. La prioridad de MASTER CPU es instrumentación y clasificación antes de ampliar densidad, seguida de simulación escalable y Loader L08/L09. No cambiar el render estable por acumular técnicas.

### CPU crítico: Rust + NASM (plusd-cpu-kernels 0.1.3)

| Hitos | Estado | Decisión |
| --- | --- | --- |
| N01, N02, N04, N05 | 🟢 Pilotos | Empaquetado, ASH2, visibilidad y bounds; proyección o datos no admitidos conservan Rust/legacy. N04: 16,42 millones de comparaciones reales sin divergencias; A/B y A/A max 1 nivel RGB8. [N04](docs/CPU-FRUSTUM-04.md). |
| N03 | 🟢 Evaluado | Mantener Rust/glam; NASM no dio ventaja repetible. [N03](docs/CPU-MATRIX-03.md). |
| N12 | 🟡 Parcial | Scratch reutilizado en empaquetado; extender sólo con presupuesto y pruebas. |
| N06-N11 | ⚪ Pendientes | Animación/skinning, física, mezcla PCM, bloques de textura (N09 prioritario junto a L08), descompresión, compactación y reducción. |

No cambiar lenguaje por intuición: medir Rust optimizado/reutilizado contra NASM, fallback en CPU/ABI no compatible, equivalencia y coste real. Véase [reglas y plan N01-N12](docs/CPU-KERNEL-ROADMAP.md).

### Puertas de calidad y rendimiento que siguen abiertas

- **C01-C03:** luz física, conservación de detalle y estabilidad temporal global. C03 local y múltiples comparaciones ya aprobadas; falta combinación de materiales y movimiento.
- **C04-C05:** caminos trazados reales y transmisión/volumen; RT selectivo no equivale a Path Tracing, vidrio/humo son pilotos. Raster no queda bloqueado por PT.
- **C06-U/C06-S:** dos bancos uncapped a 1080p, 21.600 intervalos, S17 129–133 FPS y Encuentro 75–80 FPS. El control de 10 min a 60 limitados dio 58,79 FPS y p95 17,238 ms. No afirmar 60 FPS estables globales. [C06-U](docs/C06-U02-C07-L01.md) · [C06-S](docs/C06S01-C07L02.md).
- **C07-L:** completar carga extrema, memoria residente, tiempos hasta control jugable y SSD físico, como se detalla arriba.
- **C08-C10:** robustez/escenas variadas, hardware/portabilidad y promoción. Validar AMD y GT 1030 física antes de publicar requisitos; objetivo provisional: 720p/30 raster 2 GB y RTX 3060 a 1080p/60 estándar. No publicar cifras Steam aún.
- **RVS 0.9:** identidad por capa demostrada; reconstrucción Lambert no promovida por falta de ahorro neto. VRS regional sigue optativo. No duplicar los pases ni degradar el detalle. [RVS 0.9](docs/H5-RVS09.md) · [VRS](docs/H4-VRS02.md).

**Orden de cierre, no de acumulación de efectos:** L08/N09 → L09 → C07-L/L10 → regresiones de materiales y estabilidad C03 → cadencia y robustez C06/C08 → misión y empaque beta P7/P8. Mantener Rust/Vulkan raster como ruta base y las optimizaciones experimentales detrás de opciones. SUPER GRAFO audita y registra dependencias, no sustituye pruebas ni medición. La calidad de VOID WORLD depende también del arte, actuación, animación, música/sonido y jugabilidad, no sólo del renderer.

### Laboratorio técnico: qué aprendió PlusD (29 de diciembre de 2026)

El laboratorio cinematográfico y Linterna Vectorial conserva **47 hitos locales**
de investigación, incluido lo que no produjo una mejora, más el hito de reloj
temporal. Master integra el código del laboratorio (49926fe) con la base de
Astra; las rutas experimentales conservan sus controles explícitos y no se
promueven por defecto. El historial original permanece en lab/gi-cine-01.
Integración técnica no equivale a aprobación global del Examen CINE.

| Línea | Aprendizaje verificado |
|---|---|
| Linterna Vectorial GPU | La GPU puede decidir listas indirectas residentes y compactar 225 ranuras a un comando en el banco S17. Oclusión multimalla: 42.768 -> 10.512 índices en un banco controlado. |
| Iluminación | Transporte geométrico y sondas con máscaras regionales demostrados en laboratorio; todavía no Path Tracing completo ni ganancia global certificada. |
| VRAM | 160,10–213,58 MiB de VRAM local **trazada** en cuatro bancos, no total del juego/controlador. |
| Reflejo directo A -> C | Reutilizar imágenes originales y compartir pipeline evita dos copias por cuadro; 240 copias omitidas en 120 cuadros. El coste del pase History casi desaparece en los pilotos, no todo el coste GPU. |
| Calidad y tiempo | 231 pruebas Rust aprobadas en 49926fe; reloj QA reproducible con 72/72 comparaciones RGB exactas en el ciclo de 720p. C03 local verde y C03 global pendiente. [Reloj temporal](docs/LV-TEMPORAL-CLOCK-01.md). |

[Bitácora completa, motivos, resultados y commits](docs/LABORATORIO-CINE-2026-12-29.md)
· [Ley de Ingeniería de PlusD](docs/LEY-DE-INGENIERIA-PLUSD.md)
· [Matriz de madurez](docs/MADUREZ-PLUSD.md)
· [Plan LV-GPU](docs/PLAN-LV-GPU.md)
· [Examen CINE](docs/EXAMEN-CINE-PLUSD.md)

**C06-U UNCAPPED FPS**, **C06-S cadencia estable** y **C07-L EXTREME LOAD**
son exámenes distintos: máximo rendimiento, estabilidad y preparación/carga
del mundo. No se promociona un candidato por un contador aislado ni por
una prueba breve. Se mantienen riesgos, controles y rutas de respaldo.

**Objetivos provisionales de hardware:** mínimo experimental GT 1030 2 GB,
720p/30 FPS sin RT; recomendado Ryzen 5 5600X + RTX 3060 12 GB,
1080p/60 estándar; Ultra opcional para entusiastas. No son requisitos de
Steam confirmados: deben probarse con un juego final y hardware real.

**Base de Astra:** la profundidad previa y la memoria GPU compatible están en master. En su banco 1080p, 47,39 -> 74,10 FPS entre versiones; tres tomas posteriores de 3.600 intervalos quedaron por debajo de 16,67 ms p95, con 235 intervalos tardíos de 10.800. [Método y límites](docs/PROFUNDIDAD-VOXEL.md).

### Principios

- **Rust y crates con responsabilidades claras.** El juego compone sistemas; cada crate es dueño de una API pequeña.
- **Vulkan nativo como meta prioritaria.** GPU/VULKAN/plusd-vulkan usa ash; la ruta se promocionará a estable cuando pase los hitos de fiabilidad descritos en el roadmap.
- **Contenido desacoplado del renderer.** Escenas, materiales y assets se describen como datos; el backend los convierte en recursos y comandos GPU.
- **Calidad con presupuesto medido.** Cada mejora visual se compara con una cámara, escena, hardware y resolución fijos.
- **Inspiración, implementación propia.** Las referencias públicas guían categorías técnicas; shaders, código y contenido de PlusD se desarrollan o licencian para PlusD.

## Crear en Blender y probar en PlusD

[Construcción para blender](Construcción%20para%20blender/README.md) reúne los scripts públicos de Python. El [estudio femenino de anime semirrealista](Construcción%20para%20blender/Python/Femenina/Anime/Semirrealista/README.md) permite comparar siete ajustes de rostro en Blender.

Blender es el taller de la escena. Python automatiza las tareas repetibles, desde variar las dimensiones de un mueble hasta preparar sus materiales y movimientos. Ya hay ejemplos para el [muelle](Construcción%20para%20blender/Python/Entornos/make-dock.py) y los [edificios](Construcción%20para%20blender/Python/Entornos/make-world-buildings.py). El juego conserva su propia cámara, física y render Vulkan.

**Live Link es una propuesta pendiente.** La idea es abrir PlusD una vez, mover una puerta en Blender y ver cómo gira en la vista del juego sin recompilar ni exportar un modelo a mano con cada cambio. Al publicar, el juego cargará contenido preparado y podrá arrancar sin Blender.

El [plan de Blender, Python y Live Link](docs/BLENDER-LIVE-LINK.md) explica qué automatizar, cómo probar el movimiento y cuándo pasar de una habitación a un barrio.

## Estado actual

Este inventario refleja el código y las bitácoras del repositorio al 18 de diciembre de 2026; no declara paridad con RAGE o Unreal.

- El workspace está en Rust 2024 y separa ventana, escena, terreno, juego, assets, animación, audio, vegetación, UI, visibilidad, sombras y render.
- Existe una ruta Vulkan nativa con ash y una escena de Costa/Paseo. Sus notas describen cielo y clima, sombras direccionales, iluminación PBR, oclusión aproximada, reflejos en pantalla, agua, mapeo tonal, luces locales y una primera composición de piel.
- Mandy se carga con esqueleto y animación. El cabello usa cintas derivadas de hebras y movimiento secundario aproximado; siguen pendientes la cobertura limpia de raíces, colisiones y simulación completa.
- Hay un Paseo local con vivienda, calle, muelle y vegetación, pero su cobertura de contenido, colisiones, NPC y recorrido en lancha está incompleta.
- En una prueba registrada en RTX 3060 a 1280×720, el Paseo presentó 120 cuadros. Una medición de un corte con cabello en cintas reportó medias GPU aproximadas de 8,30 ms en sombras, 4,40 ms en escena y 0,79 ms en composición. Es una observación de ese recorrido y esa configuración, no una cifra universal ni un benchmark AAA.
- El 15 de diciembre de 2026, Costa presentó 2400 cuadros en RTX 3060 con Vulkan 1.4.341 y validación activa. También pasó resize, minimizar, restaurar y cerrar, con cero mensajes de validación. Esto cierra la verificación de presentación; la inspección visual de R06g continúa pendiente.
- El 15 de diciembre de 2026, Family Time presentó por WGPU DX12 y Vulkan con escena lineal `Rgba16Float` y superficie `Bgra8UnormSrgb`; agua y HUD estuvieron activos, y ambos ciclos pasaron resize, minimizar/restaurar y cierre. La comparación visual ACES/sRGB y el fallback `Rgba8Unorm` siguen pendientes.
- La carta PBR versionada pasa una regresión de importación de ocho mapas y UV; los samplers PBR solicitan anisotropía 8× para texturas lineales con mipmaps. El laboratorio cargó en DX12 y Vulkan; falta comparar visualmente reflejos y detalle oblicuo.
- WGPU incorpora una primera etapa TAA en HDR: jitter Halton, reproyección de cámara mediante profundidad, validación de superficies y descarte reactivo para modelos que cambian, viento, marcadores y agua. El workspace pasa Clippy y pruebas; Naga valida el shader TAA y el shader raster combinado. El ciclo visual sigue pendiente porque `sandbox.exe` no logra iniciar en este entorno (`STATUS_DLL_INIT_FAILED`, antes de abrir ventana).
- Cargo sigue habilitando wgpu-game por defecto para el sandbox, pero tools/plusd.ps1 inicia ash por defecto. La ruta Vulkan nativa permanece marcada como preview hasta cerrar su hito de estabilidad. El ejemplo D3D12 no equivale a un renderer D3D12 nativo completo.

## Abrir un proyecto Vulkan

Desde PowerShell 7 en la raíz del repositorio, con las dependencias ya disponibles en la caché de Cargo, se puede verificar la estructura y ejecutar la escena de ejemplo con Vulkan nativo optimizado.

```powershell
.\tools\plusd.ps1 -Offline -StructureOnly
.\tools\plusd.ps1 -Offline -Run -Release -Backend ash -Project 'projects/Zona Cero'
```

Omitir `-Release` para depurar. El lanzador prioriza ash. La selección predeterminada de Cargo conserva el sandbox WGPU. Las pruebas de una ruta se registran por separado de las demás.

### Auditar un cambio gráfico

1. Identificar la entrada, el recurso, su dueño y la prueba de salida en la [guía de organización](docs/ORGANIZACION.md).
2. Si tienes SUPER GRAFO compilado, ejecutar `.\tools\profiling\plusd-grafo.ps1 -GrafoRoot '..\SUPER GRAFO'`. Es una herramienta opcional. Los informes quedan en `No incluye/Grafo/`.
3. Revisar los siete intervalos de GPU y los percentiles de cuadro con el [perfilador de cadencia](docs/CADENCIA-VULKAN.md). El grafo de pases identifica cuándo se necesitan las sombras y el reflejo planar. El [perfil HOST](tools/profiling/plusd-host.ps1) cubre la admisión del proyecto y su presupuesto.

La carpeta puede ser externa al repositorio. [Configuración de proyectos ash](docs/PROYECTOS-ASH.md) describe el manifiesto, los controles y la prueba de ventana. Para inspeccionar directamente un sector se conserva la ruta de Costa.

## Ejecutar la escena Vulkan de Costa

Desde PowerShell, en la raíz del repositorio:

    .\tools\plusd.ps1 -Offline -Run -Backend ash -Sector 'projects/Costa PlusD/Assets/Paseo.scene.json'

Controles documentados para el Paseo: WASD mueve al personaje; las flechas orbitan la cámara; F7 cambia clima; F8 cambia la hora; F9 alterna el mapeo tonal y F10 compara la composición.

-Offline requiere que las dependencias estén en la caché local. La ejecución Vulkan requiere un driver y SDK Vulkan compatibles.

Para registrar perfiles comparables de día y noche en Vulkan ash, consulta [docs/QUALITY-BASELINE.md](docs/QUALITY-BASELINE.md) y ejecuta `.\tools\profiling\plusd-profile.ps1`.

## Nieves: laboratorio de calidad visual

Nieves es el primer recorrido de referencia para llevar **PlusD Vulkan
nativo** de una escena estática a un mundo que responde. El circuito
Refugio → marco → Torre ya tiene materiales por píxel, luz local, sombra de
contacto, bruma, pinos con viento, huellas y sonido. El paseo verificado
en RTX 3060 a 1600×900 dio **13,55 ms de p95 entre presentaciones**;
no es una cifra de todo el Atlas.

- Ejecuta `tools\launchers\nieves\NievesVulkan.cmd` para probar el recorrido normal.
- Ejecuta `tools\launchers\nieves\NievesVulkanFractura.cmd` para el [laboratorio de destrucción](docs/NIEVES-FRACTURA.md): talleres procedurales, colisión y carga GPU opcional. La [Regla de Ojos](docs/REGLA-DE-OJOS.md) separa visibilidad GPU de física y sombras; **F8** alterna la linterna. En [interacciones y materiales](docs/INTERACCIONES-Y-MATERIALES.md), **P** empuja y **R** fractura. Los [perfiles de fractura detallada](docs/FRACTURA-DETALLADA.md) son datos editables del proyecto. Con `--fracture-wall`, el [muro GLB importado](docs/FRACTURA-GLB.md) prueba el flujo de prefractura desde un modelo cerrado. [Impacto cuadro por cuadro](docs/NIEVES-IMPACTO.md): esquirlas GPU, cortes diagonales y exportación de PNG y telemetría. [Fractura procedural](docs/NIEVES-PROCEDURAL.md): patrones por sector, semilla y golpes localizados. [Corte en vivo](docs/NIEVES-CORTE-EN-VIVO.md): una pieza puede convertirse en dos cuerpos durante el golpe. `tools\launchers\nieves\NievesDerrumbe.cmd` abre el [derrumbe con giro y nieve reactiva](docs/NIEVES-DERRUMBE.md), con [muros variados y escombros en reposo](docs/NIEVES-RUINAS.md). `tools\launchers\nieves\NievesCeldas.cmd` abre la [fractura localizada por celdas](docs/NIEVES-CELDAS.md). `tools\launchers\nieves\NievesFisica3D.cmd` abre el [derrumbe volumétrico](docs/NIEVES-FISICA3D.md) y sus [referencias de física](docs/FISICA-PRO-REFERENCIAS.md). `tools\launchers\nieves\NievesEstructura.cmd` abre el [ensayo de carga y fallo en cadena](docs/NIEVES-ESTRUCTURA.md), con mapa de juntas en **F9**. `tools\launchers\nieves\NievesViga.cmd` abre el [laboratorio FEM de flexión, vibración y rotura](docs/NIEVES-VIGA.md). `tools\launchers\nieves\NievesSolido.cmd` abre la [probeta corrotacional 3D y la inspección de la entalla](docs/NIEVES-SOLIDO.md). El [roadmap de física](docs/FISICA-ROADMAP.md) separa colisión, persistencia, fractura y efectos. Prueba la [activación por proximidad](docs/NIEVES-PROXIMIDAD.md) con `tools\launchers\nieves\NievesProximidad.cmd`. [`--fracture-save`](docs/NIEVES-RUINAS-GUARDADO.md) conserva las ruinas al cerrar el juego. `tools\launchers\nieves\NievesRestos.cmd` prueba los [roles de colisión de los fragmentos](docs/NIEVES-ROLES-RESTOS.md). `tools\launchers\nieves\NievesCaos.cmd` alterna [muros completos de piedra, madera y ladrillo](docs/NIEVES-CAOS.md).
- [Hoja de ruta de acabado de Nieves: 36 puntos](docs/NIEVES-ACABADO-36.md).
- En `tools\launchers\nieves\NievesRefugioFab.cmd`, mira el papel de la mesa y pulsa **F** para abrir la [carta de campo](docs/NIEVES-MAPA-REFUGIO.md). **F** o **Esc** la cierran. El [relé de la torre](docs/NIEVES-RELE.md) enciende las balizas y devuelve la señal a la radio. El farol proyecta [sombras locales en el refugio](docs/NIEVES-SOMBRAS-REFUGIO.md). `tools\launchers\nieves\NievesNoche.cmd` prueba el [ciclo nocturno](docs/NIEVES-NOCHE.md), con bruma y adaptación al entrar y salir.
- En Nieves, **F1** compara la [nieve de contacto y acumulación](docs/NIEVES-CONTACTO-NIEVE.md) con el material anterior. `tools\launchers\nieves\NievesNieveProfunda.cmd` añade [huellas con relieve real y control en F2](docs/NIEVES-NIEVE-PROFUNDA.md).
- Ejecuta `tools\launchers\nieves\NievesVulkanClima.cmd` para ver cómo llega una nevada,
  se deposita la cobertura y el deshielo modifica la superficie. **F7**
  reinicia la secuencia. Es un prototipo de superficie, no una deformación
  de la malla ni una simulación de erosión.
- Consulta el [laboratorio por categorías](docs/NIEVES-LAB.md) para clima,
  terreno, materiales, luz, vegetación, agua/hielo, estabilidad temporal,
  sonido, mundo reactivo, streaming y criterios de aceptación.
- La próxima prueba jugable es un circuito con dos desenlaces de energía
  (calor o radio) y una consecuencia que persiste al volver al refugio.

## Estructura

La [guía de organización](docs/ORGANIZACION.md) explica dónde añadir un módulo Rust, cuándo abrir un crate y cómo comprobar un traslado. Para listar los paquetes y revisar su ubicación, dependencias internas y límite de líneas sin compilar, ejecuta `.\tools\plusd.ps1 -Offline -StructureOnly`.

| Ruta | Responsabilidad |
| --- | --- |
| src/ | Sandbox WGPU, app nativa plusd-vulkan y módulos de la vertical slice. Ver [src/README.md](src/README.md). |
| crates/ | Ventana, escena, juego, assets, animación, audio, UI, terreno y sistemas comunes. |
| GPU/VULKAN/ | Renderer nativo Vulkan con ash, pases GLSL/SPIR-V y recursos de GPU. |
| GPU/WGPU/ | Renderer y kernel WGPU del sandbox seleccionado por las features predeterminadas de Cargo. |
| GPU/D3D12/ | Ejemplos y trabajo experimental de la ruta D3D12. |
| projects/ | Escenas y contenido organizado por proyecto. |
| assets/ | Assets de demostración y branding de PlusD. |
| tools/ | Lanzadores, verificadores y herramientas de contenido. El ejemplo host_port_dx12 vive en GPU/D3D12/. |
| docs/ | Roadmap, guías y criterios de calidad. |

El papel y el estado de cada backend están detallados en [GPU/README.md](GPU/README.md).

## Iluminacion hibrida y RVS

El [plan H0-H7](docs/PLAN-MADUREZ-HIBRIDA.md) documenta las rutas optativas de RT software, CINE, vidrio, humo y VRS regional. Raster sigue siendo la base; los resultados locales no certifican el juego globalmente. [RVS 0.1](docs/H5-RVS01.md) es la Reconstruccion Visual Selectiva de PlusD: contrato LV y oraculo espacial independiente. [RVS 0.2 GPU](docs/H5-RVS02.md) prueba compute nativo contra CPU, pendiente de integracion al render y ahorro neto. [RVS 0.3](docs/H5-RVS03.md) audita senal real y rechaza radiancia estocastica para RVS espacial. [RVS 0.4](docs/H5-RVS04.md) valida difuso directo e identidad de cara en el recinto CINE. [RVS 0.5](docs/H5-RVS05.md) verifica luces locales y variacion de albedo con diagnostico de 18 bits por canal. [RVS 0.6](docs/H5-RVS06.md) ejecuta shading selectivo residente, fusion sin copias intermedias, y mide el costo neto. [RVS 0.7](docs/H5-RVS07.md) compacta guias y mide costo/precision frente al nativo original. [RVS 0.8](docs/H5-RVS08.md) conecta productor raster y consumidor Vulkan en el frame optativo sin copiar guias. [RVS 0.9](docs/H5-RVS09.md) certifica identidad por capa y cierra el experimento sin promocion por costo neto.

## Carga predictiva en Rust

[plusd-loading 0.2.2](docs/LOADING-01.md) ordena y reserva la precarga de sectores por corredor, con trabajadores CPU acotados y upload Vulkan en el carril propietario. Es optativo hasta verificar C07-L en recorridos reales. [0.2 y leyes L01-L10](docs/LOADING-02.md): 12/12 precargas en Vulkan, repriorizacion y supresion de relecturas.

[L06 pre-residencia](docs/LOADING-03.md) y [L07 presupuesto y reentrada](docs/LOADING-04.md): ruta optativa Vulkan con dos reservas ocultas, guardia de heap y retiro por fence.

[Piloto EXTREME LOAD](docs/LOADING-05.md): cohortes de plazos agrupados y limite de payload adaptable, experimental.

[L08 grafo de assets](docs/LOADING-06.md): comando de diagnostico --plan-assets, dependencias tipadas y ondas de admision. [Ley CPU](docs/CPU-KERNEL-RULE.md): Rust por defecto, NASM CPU critico solo con evidencia.

[CPU-PACK-01](docs/CPU-PACK-01.md): experimento optativo NASM AVX2 Win64 y buffer Rust reutilizable, equivalencia y benchmark Vulkan.

[CPU kernels N01-N12](docs/CPU-KERNEL-ROADMAP.md): crate plusd-cpu-kernels independiente, FFI acotado, API Rust segura.

[CPU-ASH-02](docs/CPU-ASH-02.md): lectura por bloques y kernel ASH2 verificado, modo experimental.

[CPU-BOUNDS-05](docs/CPU-BOUNDS-05.md): min/max estatico Rust/NASM optativo, fallback conservador.

[VFX procedural M22](docs/VFX-PROCEDURAL-01.md): perfil artistico de Blender, simulacion acotada y control de particulas en Vulkan nativo.

[VFX M25](docs/VFX-PROCEDURAL-02.md): malla versionada, detalle arterial en reposo y fisica de efectos a paso fijo.

[VFX Maestro](docs/VFX-MAESTRO.md): 16 leyes, crate Rust y carriles de calidad, visibilidad e instancias.

[LVC 0.1](docs/LOADING-10-LVC.md): regla de error proyectado, transición y ciclo de representaciones compatible con Loader; render en desarrollo.

[LVC V6](docs/LOADING-16-LVC-SCALE.md): escala virtual de 180 km, profundidad de largo alcance optativa, cámara humana y límites de validación.

[LVC V6.1](docs/LOADING-17-LVC-SCREEN.md): cobertura recortada al viewport, anticipación de cámara, giro a 180 km y presupuesto gobernado.

[LVC V6.2](docs/LOADING-18-LVC-TEMPORAL.md): cadencia visual regional de clips ambientales certificados, aceleración anticipada y reloj del mundo intacto.

[LVC V6.3](docs/LOADING-19-LVC-SHADOW-CADENCE.md): cadencia GPU global por cascada de sombras, certificación exacta y fallback.

[LVC V6.4](docs/LOADING-20-LVC-WORLD.md): dependencias persistentes de sondas en el mundo, sombra fuera de cámara y puertas de calidad/rendimiento.

[L21 precarga inicial](docs/LOADING-21-COLD.md): candidato optativo, 49/51 y 51/51 sectores listos en MERIDIAN frente a 0/51, sin cambiar el orden visible ni los limites de memoria.

[L22 recorrido y telemetría](docs/LOADING-22-TRAVEL.md): 10/10 precargas durante viaje, etiquetas de fotograma y evaluación de anticipación GPU sin promover por FPS.

[L23 cadencia MASTER](docs/LOADING-23-CADENCE.md): guardia optativa del trabajo GPU por tiempo, sin aplazar carga obligatoria y sin promover por FPS.

[L24 composición y bloom exacto](docs/COMPOSE-BLOOM-ZERO-01.md): perfil diferencial a 1080p y salto de aportes nulos, optativo sin ganancia demostrada.

[Post-LOD](docs/POST-LOD.md): 24 leyes AO/Bloom, política plusd-lvc, AO-L1 3/6/12 taps por huella optativo; [Bloom-LOD 0.1](docs/BLOOM-LOD-01.md) piloto HDR anidado, opcional sin mejora de tiempo reproducible.

[Director temporal GPU 0.1](docs/DIRECTOR-TEMPORAL-01.md): cinco intervalos de composición, contratos de fallback y RVS sin duplicar motor.

[RVS-AO 0.1](docs/RVS-AO-01.md): tres candidatos auditados, fallback exacto en zonas rechazadas; no promovidos por coste.

[RVS salida espacial 0.1](docs/RVS-SCALE-01.md): 900p→1080p Ultra y salida 4K verificada; piloto opcional con referencia nativa.

[Escalas-Píxeles 0.1](docs/PIXEL-SCALES-01.md): perfiles 720/810/900p Ultra, RT QA, referencias 4K/8K y director CPU medido; 240p regional potencial.

[Escalas-Píxeles GPU 0.1](docs/PIXEL-VRS-01.md): clasificador de guías actuales y VRS 2x2 en composición, fallback nativo en niebla y mejora medida.
[Escalas-Píxeles GPU 0.2 (laboratorio)](docs/PIXEL-VRS-02.md): referencia CPU 4K y 4x4 real, dos candidatos medidos y no promovidos; se conserva 2x2.
[Pixel Edge 0.2](docs/PIXEL-EDGE-02.md): diagnóstico Vulkan de 16 muestras subpíxel selectivas por tile CPU, RGB exacto en geometría analítica; filtro espacial 0.1 archivado.

[Estabilidad dura](docs/ESTABILIDAD-DURA-01.md): examen continuo automatizado, presupuestos, percentiles y puerta de misión.

[M42 Marcha viva](docs/M42-MARCHA-VIVA.md): pulido de locomocion equipada, banco Blender y comparacion Vulkan.

[M43 Reposo vivo](docs/M43-REPOSO-VIVO.md): respiracion y postura equipada, manos y marcha M42 intactas.

## Prioridades

1. Cerrar la línea base P0 de Costa con perfiles de día/noche, revisión visual y medición reproducible.
2. Consolidar la ruta Vulkan: ciclo de vida de ventana, swapchain, sincronización, recursos y validación.
3. Cerrar el contrato de materiales y la importación de assets con mips y streaming.
4. Resolver vectores de movimiento, antialiasing temporal y estabilidad de imagen.
5. Completar iluminación, reflejos y rebote indirecto con perfiles de calidad.
6. Mejorar personajes: piel, ojos, cabello, ropa, IK y transiciones de animación.
7. Escalar el mundo con LOD/HLOD, instancias y carga de sectores.
8. Terminar el corte jugable y sostenerlo con capturas y perfiles repetibles.

Cada prioridad tiene condiciones de cierre y dependencias en [docs/ROADMAP.md](docs/ROADMAP.md).

## Licencia

El código, la documentación y el SVG original del logotipo de PlusD se ofrecen bajo Apache License 2.0. El alcance no incluye automáticamente assets de terceros, datos extraídos de otros productos, marcas ni librerías externas; sus avisos y licencias siguen siendo los que les correspondan. Consulta [NOTICE](NOTICE) y [docs/ASSET-LICENSING.md](docs/ASSET-LICENSING.md).
