# Carril diagnóstico VRAM-TRACE 0.1

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
**Semáforo:** amarillo para C07-L global; diagnóstico local comprobado en RTX 3060. No promoción de ruta de render.

- Qué hace: registra orden CPU de asignación, bind, map/unmap, destrucción y free en MemoryInfo, Buffer y FrameImage.
- Qué come: handles, requisitos de asignación, tipo/heap/flags reales del dispositivo y bytes del mapa de offset cero.
- Qué entrega: CSV optativo con secuencia monotónica y eventos efectivamente registrados después de llamadas Vulkan.
- Por qué existe: alimentar un comprobador externo de ciclo de vida y picos por heap sin añadir coste de telemetría de archivo al modo habitual.
- Dueños: GPU/VULKAN/plusd-vulkan/src/memory/mod.rs y trace.rs.
- Prueba: suite Rust, Clippy, dos ejecuciones 24 frames con validation y synchronization validation, analizador externo SUPER GRAFO.

Habilitación explícita: variable de entorno PLUSD_VK_MEMORY_TRACE con ruta absoluta nueva (create_new; no sobrescribe). Cuando no se configura, el escritor no se crea. El diagnóstico hace flush por evento y no se usa para pruebas C06, tiempos de carga o FPS. No cambia flags Vulkan, asignador, shaders ni sincronización. Si falla escritura se informa traza incompleta; rutas de errores de creación parcialmente enlazadas no se certifican con esta traza.

## Evidencia local
RTX 3060, Vulkan 1.4.341, LV12, 24 cuadros presentados por caso. S17 QA-S17-Cine-Accent 1280x720 standard y QA-Encuentro-02 1920x1080 high con PLUSD_VK_ENCUENTRO=1; PLUSD_VK_ENTRADA_FIJA=1, PLUSD_VK_VALIDATION=1, VK_LAYER_VALIDATE_SYNC=1, PLUSD_MAX_FPS=60, PLUSD_VISIBILITY_BATCH_TRIANGLES=64, PLUSD_ADAPTIVE_BOUNCE=0. Sin VUID/Validation Error observados en los logs. 53 pruebas backend y 161 binario aprobadas (214), 1 microbenchmark ignorado; Clippy backend/probe y binario con -D warnings correctos. No comparar FPS de estas trazas.

| Escena | Eventos | Alloc/free | Pico bytes asignados | Heap0 pico | Heap1 pico | Heap2 pico | Cola de vida al cierre |
|---|---:|---:|---:|---:|---:|---:|---|
| S17 | 210 | 41/41 | 105254932 | 97416192 | 1398112 | 7810948 | 0 |
| Encuentro | 334 | 62/62 | 223965828 | 214673408 | 22364160 | 9261268 | 0 |

Los tipos observados son 1/heap0 local no mapeable, 3/heap1 host visible/coherente, 5/heap2 local visible/coherente. Los picos por heap no son necesariamente simultáneos. Bytes de asignaciones instrumentadas, no VRAM total ni residencia física. La traza no prueba que todos los recursos del motor/driver estén cubiertos ni que GPU esté ociosa al liberar; no sustituye las capas Vulkan o un examen de fences. Evidencias privadas en No incluye/GI-Adaptativo-01/SG-Vulkan-Memory-01, analizador externo independiente. No se incluyen CSV, identificadores de hardware ni archivos de juego en el commit.

Siguiente: instrumentar submit, fences, retiro por generación, presupuestos VK_EXT_memory_budget vigentes por proceso y streaming. No promover C07-L sin prueba de transición, carga, VRAM y recursos pendientes.


## VRAM-BUDGET 0.1 / Maestro 0.4b
**Semáforo:** verde para muestra diagnóstica local, amarillo C07-L completo. Extensión [VK_EXT_memory_budget](https://docs.vulkan.org/refpages/latest/refpages/source/VK_EXT_memory_budget.html) se habilita sólo si está anunciada y se pide el diagnóstico. PLUSD_VK_BUDGET_TRACE=ruta absoluta nueva (sin sobreescritura). Lee VkPhysicalDeviceMemoryBudgetPropertiesEXT del dispositivo físico seleccionado; presupuesto/uso son estimaciones del proceso, dinámicas, no residencia ni garantía de disponibilidad. Se recogen muestras open/ready, antes de grabar tras fence de cuadro, después de presentar, cada ocho submit (y primero), antes/después de recrear swapchain, y closing_idle antes de destruir recursos. No modifica asignador ni resolución. Si extensión o archivo falla, diagnóstico ausente con mensaje explícito. Recreación de swapchain en ejecución aún no comprobada por este hito.

Dueños: present/budget.rs (muestra y contrato CSV), present.rs (fases), device/mod.rs (negociación), src/vulkan/frame_pacing.rs (rechaza ambas trazas en C06-U). C06-U prueba real con traza presupuesto: exit1, no crea archivo.

### Banco local
Mismo dispositivo RTX 3060, validación de Vulkan y sync, modo 12. S17 720p standard 24 frames: 11 muestras de 3 heaps; pico usage estimado heap0 139444224 B, heap1 20856832 B, heap2 12435456 B. Heap2 budget min/max 211959808/220348416 B y margen mínimo 199524352 B. 210 eventos vida, 41 alloc/free, 0 activos rastreados al cierre.
QA-LV-Multi-Closed 108 cuadros, modo12, capturas y readback explícitos, nueve fases ocultar/mostrar, cambiar ventana, liberar/recargar y reemplazar malla: 31 muestras, 404 eventos vida, 61 alloc/free, 0 activos observados. Pico usage heap0 133742592 B, heap1 24539136 B, heap2 4907008 B. Heap2 budget min/max 219488256/222175232 B, margen mínimo 214581248 B. Cero muestras sobre presupuesto, no prueba de presión. 18 capturas comparadas con banco LV12 anterior, peor exactitud 99,296875%, max 2/255, cero píxel >2. No hubo VUID/Validation Error observados. 54 pruebas backend +161 binario =215 aprobadas, un microbenchmark ignorado; Clippy backend/probe y binario -D warnings aprobados.

Evidencia No incluye/GI-Adaptativo-01/SG-Vulkan-Budget-01. Hash presupuestos S17 ddb41c43cc5060dbb672961667eddb2da8b544d9074b7571eda423eb0b8bc9f0 y ciclo 57757e610e9b211ed2dfafb210622651b0d3dfd711a0f94007eafa6c42dace70. No se incluyen trazas ni capturas. Siguiente: IDs de submit/fence/retire y eventos de streaming; presión controlada sin agotar VRAM ni tocar ajustes de hardware.


## FENCE-TRACE 0.1 / Maestro 0.4c
**Semáforo:** diagnóstico de orden observado aprobado localmente; amarillo C02 (B1 no reproducible en B2), C06/C07-L global pendiente. PLUSD_VK_FENCE_TRACE ruta absoluta nueva. Identifica cada Sync, fence y generación: reset previo a submit exitoso, confirmación al retornar wait_for_fences, device_idle en recreación/cierre, y retiro de capa diferido/inmediato con shadow_id y los dos handles de la malla. [Contrato Vulkan fence](https://docs.vulkan.org/refpages/latest/refpages/source/vkWaitForFences.html). No se añaden esperas GPU; traza mide sólo esperas existentes, duración del host antes de escribir CSV. No demuestra presentación finalizada. Se registra clear de retiro después de wait/idle; al cerrar traza optativa vacía la cola tras idle, igual condición de seguridad que Drop implícito. Otros recursos, otros device_wait_idle y transferencias no cubiertos; no cubre todos los caminos de error. Dueños command/sync_trace.rs, command/mod.rs, present.rs, present/retire.rs y guardia frame_pacing.rs.

- Lifecycle 108 cuadros, modo12, 18 capturas/readback: 388 eventos, 108 submit, 163 wait (108 primera,53 repetida,2 inicial), 3 mallas defer/release confirmadas, 6 buffers bind/destroy únicos, cero pendientes. readback transfer.rs:33 18 esperas, 55,23 ms acumulados; draw_frame 108 esperas 5,47 ms acumulados. B2 388 eventos,3/3 retiros y 6/6 buffers.
- Encuentro 1080p high, 120 cuadros sin capturas/readback, modo12, cap60, entrada fija, capas validation y sync: 484 eventos,120 submit,121 wait (119 primera,2 inicial,0 repetida), cierre idle confirma último submit. Primera espera p50 14,4442 ms, p95 15,5124 ms, max16,7382 ms. 60 mallas defer/release, 120/120 buffers únicos correlacionados, pico1 malla y 964368 bytes payload retirado estimado; cero pendientes. Sin VUID/Validation Error observados. Son tiempos host con trazas, no FPS ni tiempos GPU comparables.
- Comparación visual B1 frente a presupuesto anterior min98,6609% max3/255 (2 píxeles >2). Nueva secuencia B/A/A/B mismo ejecutable: A1/A2 min99,3092 max2, 0/18 fallos; B1/B2 min97,7744 max3,10/18; A1/B1 y A2/B1 15/18 fallos; A1/B2 y A2/B2 0/18, min99,4970 y99,5741 max2. Un B atípico; no se demuestra causa ni aprobación C02 de la traza. El modo sin traza sí superó la comparación A/A local.
- 54 pruebas backend+161 binario=215, un microbenchmark ignorado. Clippy backend/probe/binario -D warnings limpios. C06-U con PLUSD_VK_FENCE_TRACE: exit1 antes de crear traza. Evidencia privada SG-Vulkan-Fence-01; no incluir archivos de ejecución en Git.

Siguiente candidato: identificar trabajo CPU que puede hacerse antes de esperar y recursos que necesitan efectivamente un fence. No saltar el fence; varios cuadros en vuelo requieren duplicar o versionar los recursos mutables y los historiales compartidos.
