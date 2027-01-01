# Director temporal de composición 0.1 (GPU-SLICES)

01/01/2027. Autor de la idea: Eddi Andree Salazar Matos.
Base master 948c07a. Piloto de instrumentación, no scheduler adaptativo
ni reconstrucción comercial todavía.

## Responsabilidad y conexiones

Present/graph.rs ya tiene ocho pases y una cola. No duplicar el grafo:
Prepare -> Sun/Spot -> Scene HDR + Geometry + Motion + Light;
Sun/Spot -> Planar; Scene -> PathFilter opcional.
Scene, Planar, sombras, historial anterior y cachés opcionales alimentan
Compose. Compose escribe la salida; History publica el cuadro sólo tras
leerse el anterior. El compositor es el consumidor, no un segundo motor.
Los pases sin consumidores o con fuentes importadas válidas pueden
omitirse según el plan. Las barreras y recursos pertenecen al backend.

El piloto añade cuatro marcas de timestamp opcionales al intervalo Compose,
sin crear nuevas imágenes, dispatches, draw calls, barreras de recursos
ni passes físicos. Cinco intervalos: preparación de radiancia, prefiltro
Bloom, preparación de humo/vidrio, composición base, overlays.
La opción PLUSD_GPU_POST_SLICES=1 requiere PLUSD_GPU_TIMINGS para existir.
Los índices originales y salida passes_ms se preservan; post_slices_ms
indica valid=.../60. Se conserva la suma de ticks módulo timestampValidBits
y se rechaza orden inválido. No interpretar el desglose como coste aislado
de instrucciones dentro de un mismo fragment shader ni como medición
de tiempo CPU. Los timestamps son intervalos de la cola gráfica.
El coste de escenas y pases interdependientes no es aditivo por efecto.

## 24 reglas de diseño para madurar (no implementadas todas)

D01. Cada productor declara entradas/formatos/escala/estado, salida y consumidor.
D02. Un solo grafo de dependencias; validar productores antes de consumidores.
D03. Separar esencial (scene/depth/UI/base final) de aproximable.
D04. Jamás presentar un recurso sin inicializar; fallback explícito y válido.
D05. Una versión válida de una salida puede ser nativa, reducida o temporal.
D06. Reutilizar history sólo con generación, cámara, movimiento, material,
     profundidad, exposición y luz compatibles; disocclusion -> cuadro actual.
D07. Si un recurso opcional es inválido, renderizar variante económica o
     usar contribución neutra definida (AO=1, bloom=0, reflexión de entorno).
D08. Las sombras directas importantes, silueta de Rei, HUD, titanes dominantes
     y enemigos cercanos reciben prioridad. No reutilizar oclusión incorrecta.
D09. VFX, lluvia, agua, vidrio y destellos son reactivos; no arrastrar fantasmas.
D10. Presupuestar p95/p99 y reservar margen de presentación; no sólo promedio.
D11. Presupuestos completos: 16,67ms/60, 13,33ms/75, 8,33ms/120.
D12. Medir GPU por timestamp y CPU por reloj independiente; no sumarlos
     si hay solapamiento. La cola y los fences son parte del análisis.
D13. Control de admisión antes del submit con evidencia de coste anterior.
D14. No cancelar mágicamente trabajo en vuelo ni sustituir device loss por LOD.
D15. Histeresis al degradar calidad, recuperación inmediata ante giro/disocclusion.
D16. Generaciones de tamaño/escena/material; renovar descriptores bajo fence.
D17. Reusar memoria de transientes sólo si no solapan vidas y barreras válidas.
D18. Separar efectos sólo si sustituye coste real: sumar pases puede empeorar.
D19. Async compute únicamente tras medición de concurrencia, no por número de colas.
D20. RVS existente (H5-RVS01–09) es el contrato de reconstrucción; no duplicar crate.
D21. Resolución interna independiente de salida; UI y texto a resolución nativa.
D22. Primera opción espacial (filtro guiado por bordes); temporal después con
     profundidad, motion, exposición, máscara reactiva y rechazo de historia.
D23. 1600x900 -> 1920x1080: 30,56% menos píxeles de entrada; 1440x810:
     43,75%; 1920x1080 -> 3840x2160: 75%. No es ahorro GPU garantizado
     ni igualdad con salida nativa; medir reconstrucción, memoria y calidad.
D24. Promover sólo con A/B/B/A, p95/p99, escenas móviles, primer plano,
     agua, vidrio, teletransporte/restauración, y fallbacks verificables.

## Inspiración pública

- [Unreal RDG](https://dev.epicgames.com/documentation/unreal-engine/render-dependency-graph-in-unreal-engine): productores, dependencias, vida de recursos.
- [Khronos timestamp queries](https://docs.vulkan.org/samples/latest/samples/api/timestamp_queries/README.html): medir intervalos de pases.
- [Khronos barreras](https://docs.vulkan.org/samples/latest/samples/performance/pipeline_barriers/README.html): no detener etapas sin necesidad.
- [AMD FSR1](https://gpuopen.com/manuals/fidelityfx_sdk/techniques/super-resolution-spatial/): reconstrucción espacial.
- [AMD FSR2](https://gpuopen.com/manuals/fidelityfx_sdk/techniques/super-resolution-temporal/): reconstrucción temporal, profundidad, movimiento y máscaras.
- [NVIDIA DLSS](https://developer.nvidia.com/blog/?p=95492): superresolución primaria, diferenciada de generación de cuadros.
PlusD sigue Vulkan nativo y RVS propio; no declara ser DLSS o FSR.

## Evidencia RTX 3060

Release SHA 5FB1599EB74A64F2D943DCB36AEE43C935504E283F078A6D1C2D1DE9127C3E77.
Cinco perfiles a 1920x1080 high en copia L22, 361 cuadros por pasada.
Últimos cuatro bloques (240 muestras) de GPU, medias en ms:
| Variante | Compose | Radiancia | Bloom | Humo pre | Base | Overlays |
|---|---:|---:|---:|---:|---:|---:|
| A1 sin detalle | 5.44330 | — | — | — | — | — |
| B1 detalle | 5.63177 | 0.00000 | 0.00010 | 0.00000 | 5.62197 | 0.00965 |
| C detalle + Bloom | 5.49310 | 0.00000 | 0.02942 | 0.00000 | 5.46352 | 0.00015 |
| B2 detalle | 5.57290 | 0.00000 | 0.00013 | 0.00000 | 5.57263 | 0.00013 |
| A2 sin detalle | 5.58370 | — | — | — | — | — |
Detalle A promedio 5.51350 y B 5.602335 (+1.61%).
No confundir instrumentación con aceleración. Sin prueba repetible del
candidato Bloom en este único C. Radiancia y humo pre no activos en el banco.
Los 18 bloques detallados de B1/C/B2 reportaron 60/60 válidos,
1080 subdivisiones; 1805 cuadros profile. En M81 1080p + Vulkan validation,
120 cuadros presentados, 120 prefiltros Bloom, un bloque detallado 60/60
(compose 6.0734, bloom 0.0351, base 5.9716, overlays 0.0667 ms).
Sin errores VUID/SYNC-HAZARD/Validation Error observados.
104 backend pruebas, una ignorada previa; Clippy y Release correctos.
Primer intento sin PLUSD_STREAM_ASYNC rechazó el banco con más de 32 capas;
primer intento validation rechazó frame pacing con 120 cuadros (<122).
Ambos controles de arranque se respetaron y se repitieron con flags correctos.
Evidencia privada No incluye/GPU-SLICES-20270101-113100.
Propietario timer.rs y cinco líneas en passes.rs (996 líneas físicas).
Siguiente: clasificar draw de escena y medir familias internas de shader
con perfiles existentes L24, después sustituir un trabajo completo por
reconstrucción espacial con RVS. No crear nuevas texturas por reflejos
o efectos hasta justificar coste y contratos. Resistencia 30/60 al final.