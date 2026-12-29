# EXAMEN CINE — Ley de iluminación adaptativa PlusD (v0.1)
**Dirección e ingeniería:** Andreé Salazar.  
**Referencia:** RenderMan como principio de muestreo, ReSTIR como referencia de reutilización; no incorporación de código externo.
**Estado:** examen de promoción. Una técnica experimental puede aprobar un banco y seguir amarilla para el juego. Nunca se hace pasar una prueba de microescena por toda la producción.

## Regla cero
Blender dirige la escena y PlusD ejecuta las decisiones visuales. No reducir calidad, geometría, luces o resolución de forma silenciosa para ganar FPS. Toda optimización debe declarar entrada, salida, coste, propietario y evidencia. Conservar ruta anterior y candidato aislado hasta verificar. Documentar hash de binario, fuente, assets, configuración, resolución interna/salida y GPU.

## Puertas obligatorias
| Puerta | Criterio estricto de aprobación |
|---|---|
| C01: luz física | Material PBR con reflectancia acotada, rugosidad/metales coherentes, rebotes sin ganancia de energía injustificada, contactos y sombras congruentes. Comparar mismos encuadres con referencia Blender Cycles de alta muestra y exposición calibrada; sin fugas de luz, efecto espejo indebido, fuentes duplicadas u oclusión inventada. |
| C02: detalle y conservación | Para optimizar ruta existente, comparación digital A/B determinista a 1080p y 720p: al menos 99% de píxeles idénticos en banco fijado y diferencia máxima de 2/255 por canal; si la técnica cambia deliberadamente calidad, justificar diferencias mediante referencia e inspección de superficies finas, cabello y siluetas, sin suavizar el voxel. No aprobar por SSIM o media solamente. |
| C03: temporal | Cámara lenta, giro rápido, aproximación a Rei, lluvia, foco móvil, fractura y teletransporte: ninguna estela visible, parpadeo, luz de un objeto ausente o reutilización con profundidad/normal/material incompatibles. Invalidar al cortar cámara, cambiar iluminación/material, retirar geometría o destruirla. Mantener buffers de iluminación separados del historial de color si se reutiliza GI. |
| C04: caminos reales | No llamar Path Tracing a un rebote de pantalla o raster con reflejos. La nueva ruta debe trazar trayectorias reales en estructuras de aceleración, considerar visibilidad y energía en cada interacción, documentar muestras y rebotes, incluir rayos fuera de pantalla cuando corresponda, comparar referencia. Si se aplica ReSTIR, verificar reservorios, pesos, selección, reutilización y visibilidad; no confundir con mezclar color antiguo. |
| C05: transmisión y volumetría | Vidrio con IOR, reflejo/transmisión/fondo correctos; humo con profundidad, extinción y sombras coherentes. Agua y fuego no pueden compartir respuesta óptica incoherente. Revisar S17, puerto, estación y corredor nocturno. |
| C06: cadencia y rendimiento | RTX 3060 12 GB: 1920×1080 salida, estándar real declarado. Tres repeticiones A/B con 3.600 intervalos después de 120 de calentamiento, alternar orden, sin captura ni validación durante benchmark, misma escena. p95 <=16,67 ms; p99 <=20 ms; no empeorar p95/p99; objetivo de promoción a 60 FPS estrictamente sostenidos: 0 intervalos >16,67 ms en recorrido declarado. Medir mínimo 10 min heterogéneos, registrar peor fotograma y tasa fuera de presupuesto. Comparar pases sin atribuir tiempos solapados dos veces. |
| C07: recursos y escalabilidad | Medir RAM y VRAM máximas, mantener reserva real de VRAM (objetivo inicial <=10 GiB en GPU de 12 GiB); sin paginación por falta de memoria. No saturar CPU con lecturas redundantes ni recargar assets sin necesidad. En túnel y frontera de sector, precargar por SSD antes de entrar, liberar solo tras valla y mantener estado de historia, sin borrar assets. Verificar sin pantallas visibles, pérdida de control o memoria creciente. |
| C08: variedad y robustez | Cuatro bancos: cabina S17 (vidrio, manos, neón), estación/tren (cámara y streaming), encuentro/lluvia/fracturas (dinámicos), puerto/titán (escalas y sombras). Ejecutar por separado y juntos. Sin errores Vulkan, recuperar ventana, cambiar presets, volver a juego sin afectar audio ni input. |
| C09: portabilidad | Mantener raster/híbrido estándar; PT adaptativo opcional; ultra explícito. No depender de una sola GPU para arrancar. Test físico en RTX 3060 y cuando exista RX 9060 XT con mismas entradas, no afirmar compatibilidad sin prueba. |
| C10: promoción | 100% de puertas pertinentes según alcance. Fallo o regresión: conservar candidato y evidencia, no cambiar default ni romper compatibilidad. No añadir tres técnicas juntas sin aislar cuál produjo resultado. Examen repetible, sin cifras inventadas. |

## Banco inicial: GI adaptativa 01
Método acota la suma descartada a 0,0015 unidades HDR lineales por componente relativo al estimador de rebote de pantalla existente. No activa un path tracer. PLUSD_ADAPTIVE_BOUNCE=0 preserva ruta; 1 descarta contribuciones después de leer material; 2 prueba límite previo y conservador que puede ahorrar lecturas, todavía candidato. Debe pasar matemáticas y GPU. Si no mejora percentil y no demuestra ventaja en otras escenas, no promocionar.

## Orden de investigación posterior
1. Concluir comparación GI 01 y medir el coste de cada pase.
2. Separar contribución de rebote del historial genérico: preparar radiancia y geometría para reutilización temporal con rechazo robusto, sin usar historial de color como GI.
3. Implementar trazado selectivo de caminos reales sobre BVH: un rebote indirecto primero, con iluminación emisiva y visibilidad fuera de pantalla; conservar fallback. Una muestra por píxel como hipótesis: medir error/ruido, nunca prometer rendimiento.
4. Probar muestreo adaptativo por energía/varianza, reservorios y denoiser guiado por normal/profundidad, cada cambio aislado.
5. Añadir transmisión real y volumen solo tras pruebas de calidad y coste. Comparar estándar, adaptativo y ultra.

## C07 / C08: visibilidad dinamica de la camara (Linterna 01)
El mundo no desaparece fuera del encuadre. El pase primario debe enviar solo rangos que puedan intersectar las seis caras del frustum actual, sin depender de sectores manuales ni de la posicion central del objeto. La prueba conservadora preserva cajas que cruzan el limite, geometria dinamica de desplazamiento desconocido y el frustum independiente de cada luz o reflejo. Los BVH de iluminacion, fisica, IA, estado narrativo y precarga SSD no se recortan por la camara principal.
Candidato 01: reemplaza la aproximacion rectangular de perspectiva por planos laterales con soporte de caja; ortografica intacta. Test diagonal antes conservado en exceso, ahora rechazado; caja que cruza el borde y camara invalida se conservan. 42/42 pruebas backend, fmt y Clippy aprobados; GPU A/B pendiente.
Siguiente: oclusion conservadora por profundidad jerarquica (Hi-Z) solo para opacos, con rechazo de historial al giro o TP; no usarla como prueba de invisibilidad para luces, vidrio, reflejos o sombras. Ensayar A/B con PLUSD_SCENE_UNCULLED y control anterior: indice/triangulos enviados, llamadas, coste CPU/GPU, p95/p99, comparacion visual 720p/1080p y giro rapido. Sin promocion hasta C02/C03/C06/C07/C08.

## Ley LV
Contrato y fases: [Ley de Linterna Vectorial (LV 0.1)](LEY-LINTERNA-VECTORIAL.md). C07/C08 autorizan experimentos, no promocion sin C02/C03/C06.
