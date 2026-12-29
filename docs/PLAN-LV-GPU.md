# Plan maestro LV-GPU hasta Linterna Vectorial 1.0
**Idea, autor y dirección:** Eddi Andreé Salazar Matos. PlusD / VOID WORLD. 29 de diciembre de 2026.
**Propósito:** que CPU prepare el entorno, sus contratos y cambios; que GPU decida y ejecute el trabajo gráfico residente sin requerir listados de dibujo enviados por CPU por cuadro. No sustituye Vulkan, ni la simulación del mundo, ni el papel de Blender como director de arte.

## Regla de ingeniería
No medir entusiasmo. Cada fase tiene contrato, hipótesis, riesgo, prueba negativa, evidencia física, consumo, rollback y semáforo. Nunca promover por reducción de un contador aislado. Cero reconstrucción innecesaria de trabajo válido; si no puede demostrarse invisibilidad, conservar. Si el experimento pierde rendimiento o calidad, conservar la ruta anterior. El master no se cambia hasta completar el examen y acordar promoción.

## División de responsabilidades hasta 1.0
| Autoridad | Dueño | Entrega / obligación |
|---|---|---|
| H0 Mundo soberano | CPU/juego | estado, identidad de entidades, físicas, IA, historia, audio, ediciones verificables |
| H1 Atlas y grafo espacial | CPU inicial / GPU residente | ID y generación, AABB conservadoras, jerarquías, dependencias; cambios incrementales |
| H2 Cámara y eventos | CPU | parámetros, pose, lente, TP y delta de mundo; no construye lista de dibujo cada cuadro |
| H3 LV-GPU | GPU | validar contrato, recuperar, probar visibilidad/oclusión, decidir trabajo, conservar estado y publicar cantidades indirectas |
| H4 Memoria/SSD | gestor CPU + GPU | residencia, prefetched, presupuesto, retirada tras valla, recursos no disponibles nunca se inventan |
| H5 Render | GPU | consumir comandos indirectos, materiales, sombras/reflejos/transportes, VFX y presentación |
| H6 Medidor | CPU observación diferida | evidencia de tiempos, pérdidas, recursos y errores; nunca gobierna por readback obligatorio |

## Fases obligatorias
| Hito | Entrega técnica y criterio de cierre | Situación |
|---|---|---|
| LV-GPU 0.1 — Contrato | LVH1 48 bytes, verificación de tamaños/generaciones/rangos, atlas residente y productor/consumidor indirecto real. Rechazar truncado, generación antigua y rango inválido. | Verde en sonda física RTX 3060: cd30f31. |
| LV-GPU 0.2 — Dibujo real | Vulkan consume argumentos generados por GPU en mallas opacas acotadas; fallback CPU; reflejos y sombras independientes. Comparar rangos exactos con oráculo e imagen 720/1080. | Verde técnico limitado: 14a19ea; S17 exacta, C06 amarillo. |
| LV-GPU 0.3 — Memoria de decisiones | Clave exacta por cámara/generación, despacho cero si no cambió. Invalida y recupera al cambiar/denegar. | Verde funcional: 97a2641; S17 239/240 reusos, encuentro 193/240. Rendimiento aún amarillo. |
| LV-GPU 0.4 — Compactación | Fusionar rangos contiguos en orden dentro de GPU; publicar número real de comandos en contador residente. Usar `vkCmdDrawIndexedIndirectCount` sólo con feature/límite verificados, fallback LV6. Cerrar: S17 225 ranuras -> 1 comando cuando todos visibles; encuentro lista de comandos idéntica al CPU plano coalescido; cero draw oculto por error. | Verde funcional en RTX 3060, S17 225→1; encuentro 295→14, C06 amarillo. |
| LV-GPU 0.5 — Jerarquía espacial | Construir atlas de celdas coherentes (no por orden incidental de exportación), padres contienen hijos. GPU consulta de arriba abajo y evita hojas si padre entero dentro/fuera. Admisión por coste, tamaños y permanencia; orden final estable. Cerrar: test de 360 giros, bordes del titán, distintos frustums, cámara dentro, mallas tiny/dispersas/masivas. Reducir visitas efectivas vs plano, no degradar p95. | Verde funcional limitado: 16 padres/0 hojas S17; modo9 decide fallback GPU en encuentro. C06 amarillo. |
| LV-GPU 0.6 — Haz óptico | El haz no es punto aislado. Certificar occluder sólido u opaco mediante geometría/depth; prueba convexa o Hi-Z conservadora con profundidad correcta, proteger vidrio, partículas, ranuras y near plane; descartar sólo volumen enteramente oculto. Cerrar: mismo render que sin recorte con geometría fina y movimiento, menos índices/primitivas GPU que frustum, coste inferior al ahorro. | Primer banco físico de misma malla: 74,91% índices evitados, C02 aprobado; 0.6.1: certificado exterior revocable, 75,42% índices evitados en banco multimalla; cinco C02 locales; 0.6.2: transición dinámica real de APIs en banco 108 cuadros, 18 C02 locales; faltan vidrio transparente, física jugable y C06 global. |
| LV-GPU 0.7 — Grafo de cambios | Generación de objeto/celda y dependencias locales, invalidación por fractura, puerta, escala/edición, cambio de material y TP. Protocolo CPU delta; GPU consume eventos y actualiza los grupos afectados. Sin invalidar todo por un golpe, sin IDs reusados prematuramente. Cerrar: cambio simulado pequeño invalida exactamente la clausura de consumidores, afecta su draw y el de sombra/reflejo si corresponde; controles negativos de edición repetida, doble golpe, retiro, error epoch. | Pendiente. |
| LV-GPU 0.8 — Residencia y continuidad | Atlas/reserva GPU con presupuestos, gestión CPU de SSD/RAM/VRAM y vallas, prefetch predictivo por posición/velocidad/cámara/destino, LOD explícito y fallback seguro. No borrar el mundo cuando no se mira. Cerrar: tren/TP y portuario, giro rápido, no pantalla de carga, no picos RAM/VRAM fuera de presupuesto ni GPU esperando lecturas síncronas de disco. | Pendiente. |
| LV-GPU 0.9 — Orquestación | Lotes estables, doble juego en vuelo, reutilización de comandos según versión (TELAR), publicar cambios por carriles y barreras mínimas; CPU prepara mundo y envío legal Vulkan. Sin readback para elegir trabajo por cuadro. Compresión/agrupación y compatibilidad según capacidades reales. Cerrar: trazabilidad en varias GPU y comparación de latencia CPU, GPU, memoria y reapertura de ventana. | Pendiente. |
| LV 1.0-RC — Examen total | Integrar con escenas aprobadas, rutas de luz independientes y configuración de calidad de PlusD. No perder física, materiales, historia o controles para ganar rendimiento. Cerrar C01–C10 del EXAMEN CINE, incluidos los criterios LV detallados abajo. | Pendiente. |
| LV 1.0 — Promoción | Si todas las puertas pasan, proponer estándar, mantener control plano/unculled, README/changelog/paquete y evidencia; master se promueve explícitamente y conserva rollback. | Bloqueado por RC. |

## Banco de pruebas y métricas innegociables
- S17 cabina: vidrio, neón, manos, cámara lenta/rápida. Estación/tren: recorrido y TP. Encuentro: zombis, lluvia, fractura, movimiento. Puerto/titán: escala y fuentes/objetos fuera de pantalla. Banco especial de habitación opaca con ranura, vidrio, dos paredes y volúmenes finos.
- Prueba visual A/B 720p y 1080p, entradas/pose/tiempo/luz/fotograma iguales. C02 objetivo >=99% RGB exacto y max 2/255 en optimización conservadora; diferencias intencionales de calidad contra referencia. Si el control 0/0 no es determinista, corregir el banco antes de calificar.
- En GPU: comandos generados, índice total/visible, grupos visitados por etapa, envíos reales, draw slots y comandos ejecutados, tiempo selección/compute/escena/comp/lighting, NO confundir ranura con primitiva rasterizada. Contadores diagnósticos fuera del benchmark, espera al final; validación Vulkan/Sync y SPIR-V.
- CPU: preparación mundo, grabación/envío, selección, actualización por delta, espera fence separada. Diagnóstico de cada fase; no sumar tiempos GPU solapados.
- Rendimiento RTX3060 1080p: al menos 3x3600 intervalos luego de 120 calientes, A/B alternado, misma escena y calidad; p95 <=16,67ms, p99 <=20ms, sin regresión, objetivo estricto 0 intervalos tardíos. Recorrido heterogéneo >=10min sin artefactos, crash, problemas de audio/input ni memoria creciente. No promoción por una sola captura.
- RAM/VRAM/SSD: máximo observado, reserva VRAM inicial <=10 GiB de 12GiB, presupuesto por región, fallos de residencia/bytes SSD, tiempo de entrada y picos. Distinguir carga inicial CPU/SSD de render; medir desde arranque hasta primer frame interactivo y cambio sin pantalla.
- Seguridad de datos: cabeceras con firma/version/tamaño/generación, límites explícitos, sin tipos host dependientes; validación de negativos antes de ejecutar. No confiar en AABB arbitraria como sólido ni en una muestra de rayo como prueba de invisibilidad.
- Portabilidad: perfil Vulkan real, fallback; AMD/Intel solo se afirman tras pruebas en hardware. No exigir path tracing ni extensiones propietarias para estándar.
- Promoción: sólo puertas en verde con evidencia reproducible por binario y escena. No mezclar cifras TELAR con PlusD. Rojo = pérdida/validación; amarillo = hipótesis o rendimiento no probado; verde = resultado demostrado en su alcance.

## Prioridad práctica
La mejora siguiente más barata en software es 0.4: resolver la diferencia entre varios slots procesados por GPU y un solo rango contiguo necesario. No adelantarse a 1.0 ni invertir en grandes reescrituras de escena antes de que 0.4 demuestre una ganancia real. A partir de ahí, iterar fase por fase; un guardián tiene autoridad para detener el candidato sin eliminar el código anterior.
