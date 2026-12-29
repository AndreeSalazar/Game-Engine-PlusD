# Carril diagnóstico VRAM-TRACE 0.1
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
