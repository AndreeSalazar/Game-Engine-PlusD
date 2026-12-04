# Primer Juegos de Prueba Shooter

[Estación de Inercia](Estacion%20de%20Inercia/README.md) es el primer proyecto. Empieza en el **Patio de calibración** y crecerá hacia una región recorrible con instalaciones industriales, calles, interiores, enlaces de servicio y sectores de paisaje. La herramienta gravitatoria permite mover una carga. Los portales permiten ver y atravesar otra zona, incluso cuando está a kilómetros. El circuito mínimo termina al llevar una batería a su receptor y abrir una salida.

La escena actual es un bloque de arte con cámara libre. El GLB del patio incluye dos marcos, batería y receptor estáticos. Las páginas de terreno de 32 m, dirección de sombras, visibilidad y LOD de terreno ya tienen base en el motor. El patio todavía usa el terreno fijo y la carga de escena actual. [Reglas de Game PlusD](../../AGENTS.md)

## Estructura y propiedad de los archivos

| Ubicación | Propiedad |
| --- | --- |
| `Estacion de Inercia/ProjectSettings/` | Arranque, ventana y parámetros propios del proyecto. |
| `Estacion de Inercia/Assets/Scenes/` | Escenas, apariciones y colocación de objetos. |
| `Estacion de Inercia/Assets/Environment/` | GLB y materiales originales compatibles con el importador. |
| `Estacion de Inercia/Assets/World/` · prevista | Índice de sectores, enlaces, fronteras, reglas de generación y contenido autoral. |
| `Estacion de Inercia/Assets/Gameplay/` · prevista | Datos de batería, receptor, puerta, apertura, herramienta y objetivos. |
| `Estacion de Inercia/Assets/Audio/` · prevista | Sonidos identificados por uso, superficies y ambientes. |
| `../../crates/` | Algoritmos y APIs del motor reutilizables. |
| `../../src/` | `sandbox` adapta acciones, estados, consultas y recursos entre crates. |
| `../../tools/` | Conversión y generación reproducible. Crear un formato o carpeta de contenido cuando una escena lo consuma. |
| `../No incluye/` | Investigación gráfica, planes de detalle, capturas, datos de prueba y bitácoras locales. |

## Base de crates existente

| Crate | Recibe → entrega | Uso en el Shooter |
| --- | --- | --- |
| `plusd-window` | Eventos nativos → ventanas, foco, ratón y tamaño físico | Captura de ratón, pantalla y recuperación de foco. |
| `plusd-render` | Vistas, mallas, poses, luces y tamaños → cuadros y recursos GPU | PBR, sombras, HDR, reflejos, agua y futuras vistas de portal. |
| `plusd-scene` | Posición, orientación y ajustes → vista y consultas de cámara | Primera persona, inspección y cámara de destino. |
| `plusd-terrain` | Semilla y página → terreno, índices, límites y LOD | Suelo reproducible y bordes compatibles en regiones grandes. |
| `plusd-visibility` | Vista y límites → candidatos visibles | Descarte por vista principal y vistas de portal. |
| `plusd-shadow` | Luz y volumen de interés → proyección CPU de sombra | Proyección solar estable. Los mapas GPU los posee el renderer. |
| `plusd-assets` | GLB → geometría, materiales, texturas, jerarquía y clips | Importación y validación de mapas y objetos. |
| `plusd-animation` | Nodos, clips y tiempo → poses y deformación CPU | Puertas, manos, herramienta y personajes. |
| `plusd-game` | Acciones, tiempo y consultas de suelo → estado de juego | Base probada en Family Time. La primera regla del Shooter se integra en su propia composición hasta justificar una API compartida. |
| `plusd-audio` | WAV y comandos de mezcla → muestras y salida de dispositivo | Sonidos de carga, impacto, paso y receptor. Posicionamiento y acústica son trabajo pendiente. |
| `plusd-ui` | Estado y dimensiones → geometría de HUD | Mira y avisos de alcance, masa, bloqueo y destino listo. |
| `plusd-vegetation` | Semilla, densidad y superficie → instancias | Vegetación rural bajo presupuesto de densidad y distancia. |

El ejecutable conecta los crates. Cada biblioteca mantiene su API pública y se verifica por separado. Se abre un crate cuando tiene un consumidor, una frontera de datos y una prueba independiente. La física, el direccionamiento del mundo y la política de residencia cumplen papeles distintos. Las vistas de portal, los desacoples de profundidad y la historia temporal pertenecen al renderer porque comparten formatos, recursos y ciclo de vida GPU. Los algoritmos que lo permiten usan `no_std`. La plataforma, la E/S y los backends de escritorio usan `std` donde lo requieren.

## Escala y recorrido

Estas dimensiones son metas propuestas. Cada salto amplía la zona jugable después de comprobar la anterior con el mismo guion de pruebas.

| Hito | Escala | Qué demuestra |
| --- | --- | --- |
| **S0 · Patio** | Geometría principal de decenas de metros | Encuadre, visibilidad y controles. El circuito de batería se prueba aquí primero. |
| **S1 · Dos instalaciones** | Destino a **1 km** | Plano de ambos extremos, vista coherente y tránsito sin perder la carga. El área entre instalaciones puede entrar por partes. |
| **S2 · Distrito** | **4 × 4 km**, 16 km² | Calles, interiores, ruta alternativa por carretera, puntos de referencia, persistencia de los cambios y carga con movimiento rápido. |
| **S3 · Región** | **16 × 16 km**, 256 km² | Conexiones entre distritos, entorno rural, perfiles de densidad y un conjunto acotado de celdas residentes al desplazarse por tierra y por portal. |

**Posición.** Guardar un sector firmado y una posición local en metros. Normalizar cruces de borde y restar el origen de cada vista en CPU antes de enviar posiciones `f32` a GPU. El guardado usa IDs persistentes y coordenadas globales. La simulación, el audio, las sombras y las cámaras reciben el cambio de origen en el mismo límite de actualización.

**Carga.** Priorizar la proximidad, la velocidad, la ruta y el destino del portal. Preparar colisión y datos de juego antes de habilitar el tránsito. Preparar geometría y materiales antes de mostrar la vista completa. Aplicar presupuestos de CPU, GPU y subida por cuadro. Cancelar solicitudes obsoletas y retener temporalmente sectores de salida para evitar ciclos de carga y descarga.

**Continuidad.** Un portal puede estar esperando datos, listo, bloqueado o retirándose. La vista puede degradar resolución dentro de su presupuesto. Antes de cruzar, verificar apertura, volumen del actor, salida libre y destino residente. Confirmar el cambio de poses, velocidades, pertenencia de sector y sujeción de la batería en la misma actualización de simulación.

## Carriles y comprobaciones del juego

| Carril | Dueño y contrato de datos | Por qué y comprobación de salida |
| --- | --- | --- |
| 🟡 **E00 · Patio** | Proyecto aporta escena, GLB, escala, iluminación y aparición. | Capturas fijas desde vestíbulo, patio y galería. Recorrer con cámara libre. Repetir en ambos backends. |
| 🟡 **E01 · Control y física** | `sandbox` convierte teclado y ratón a acciones. Un candidato `plusd-physics` consume colisionadores y paso fijo y devuelve contactos, poses, barridos y rayos. | Paso, salto y caída, superficies, esquinas, pendientes, puertas, objeto rápido y pérdida de foco. Comparar simulación con dibujo a 30, 60 y 120 Hz. |
| 🟡 **E02a · Herramienta** | Lógica del Shooter consume rayos, masa y acciones. Entrega fuerza o impulso limitado, estado de agarre y eventos. | Probar atraer, sostener, soltar y empujar. Medir jitter y energía al mover el objetivo. Probar masa excesiva, oclusión, pérdida de captura y reinicio. |
| 🟡 **E02b · Tránsito** | Sistema de tránsito consume poses previa/actual, volumen y par de marcos. Entrega cambio de pose, orientación y velocidades. | Probar reversibilidad, cruces rápidos, cruces consecutivos, objetos grandes, portal de salida ocupado y actor con carga. Verificar que cada actor exista una sola vez. |
| 🟡 **E02c · Imagen del portal** | `plusd-render` recibe transformación, apertura, vista y recursos de destino. | Verificar perspectiva en giro lateral, plano de recorte al acercarse, profundidad, oclusión, resize y desaparición de la apertura. Primera entrega con profundidad 1 y límite de vistas. |
| 🟡 **E03 · Arte** | Contenido aporta materiales y luces por zona. El renderer combina raster, sombras, HDR y perfiles de ambiente. | Comparar hormigón, asfalto, acero, pintura y vidrio bajo dos iluminaciones. Revisar escala de texel, normal, rugosidad, reflejos, penumbra y contacto. |
| 🟡 **E04 · Circuito** | Juego, UI y audio consumen estados y eventos de herramienta, receptor y puerta. | Completar la secuencia de batería y recuperarse ante caída, destino bloqueado, reinicio y cambio de sector. Avisos legibles y sonidos distinguibles. |
| 🟡 **M01 · Mundo** | Candidato `plusd-world` recibe sector y posición local. Entrega direcciones e IDs estables. | Probar coordenadas negativas, bordes, dos orígenes de vista simultáneos y un salto de 1 km sin perder precisión local. |
| 🟡 **M02 · Streaming** | Candidato `plusd-streaming` consume fuentes de interés y presupuestos. Entrega prioridades, cancelaciones, residencia y descarga. `sandbox` maneja trabajadores y E/S. | Cruce repetido de sectores, retroceso y portal frío. Verificar continuidad, recuperación si falta un sector, memoria acotada y trabajo de disco fuera de `RedrawRequested`. |
| 🟡 **M03 · Autoría y persistencia** | Proyecto aporta sectores, calles, interiores, prefabs, redes y puntos de interés. Candidato `plusd-save` recibe instantáneas versionadas e IDs. | Validar duplicados, referencias, recursos ausentes, migración, guardado atómico y recuperación de archivo truncado. Reconstruir batería, puerta y posición después de descargar la celda. |
| 🟡 **M04 · Mundo activo** | Juego define qué simular cerca y a distancia. Física y candidatos de navegación reciben superficies, obstáculos y destinos. | En el distrito, probar agentes, tráfico de prueba y obstáculos entre celdas. Acotar activación de física, animación y audio por distancia e interés. |
| 🟡 **E05 · Estrés y diagnóstico** | `sandbox` repite recorridos. CPU y renderer entregan tiempos, capacidades, memoria y recuentos. | Reproducir 0/1/2 vistas y 0/32/128 cuerpos. Agregar carga de carretera y destino frío. Mantener una captura comparable y publicar p95/p99 por backend. |

### Carriles de calidad del motor

- [ ] **Assets y autoría.** Verificar orientación, metros, UV, tangentes, mapas lineales frente a sRGB, origen, licencias y exportaciones reproducibles. Abrir prefabs y Live Link cuando exista una escena que los utilice.
- [ ] **Render base.** Validar materiales PBR, sombras de sol y luces locales, cielo, niebla, agua, sondas, decals, transparencia y partículas. Comparar la ruta raster con efectos habilitados individualmente.
- [ ] **Iluminación avanzada.** Probar iluminación indirecta, exposición, LUT y SSSS por material en escenas pequeñas. Usar path tracing como referencia seleccionable con semilla, muestras, escena y capacidades registradas. Mantener la ruta DX12/Vulkan sin CUDA como requisito.
- [ ] **Estabilidad temporal.** Incorporar profundidad y vectores de movimiento antes de evaluar TAA y escalado. Probar transparencias, geometría que acaba de aparecer, resize, cruce de portal y cambio de origen. Reiniciar historia cuando corresponda por vista.
- [ ] **Geometría escalable.** Medir instancias, frustum, oclusión, LOD y HLOD por sector antes de evaluar clústeres de detalle o geometría virtualizada. Comparar costuras, error de silueta, memoria y ms GPU.
- [ ] **Experiencia de juego.** Validar entrada reasignable, cámara, HUD, audio 3D, animación, interacciones, guardado y accesibilidad. Tratar vehículos, multijugador y replicación como ampliaciones con carriles y pruebas propias.
- [ ] **Empaquetado.** Arrancar desde un checkout limpio sin `No incluye/` y validar rutas relativas, versión de datos, errores de lectura y regresiones en Family Time, New Scenes y el Embarcadero.

## Puertas de verificación

1. **Antes de compilar.** Registrar qué hace, qué come, qué entrega, por qué, archivos dueños y prueba. Ejecutar `tools/plusd.ps1 -Offline` para verificar los límites de 1000 líneas, fronteras de paquetes, formato, Clippy y pruebas. Las bibliotecas propias mantienen `unsafe_code = "forbid"`.
2. **Plataforma.** Registrar Windows, adaptador, backend, resolución y preset. Probar arranque, foco, captura y liberación, redimensionado, DPI, minimizar/restaurar y cierre.
3. **Repetición.** Guardar semilla, revisión, ruta, duración, cámara, paso de simulación y escenarios frío/caliente. Medir por separado ms CPU y GPU, p95/p99 de tiempo de cuadro, subidas, CPU/VRAM estimadas, celdas residentes, vistas, draws y triángulos. Anotar disponibilidad de timestamps.
4. **Presupuesto inicial de evaluación.** Usar 1280 × 720 y una RTX 3060 como línea base ya disponible. Probar una meta de 60 FPS, equivalente a 16,7 ms por cuadro, e informar también p99, peor salto y memoria. Fijar presupuestos de escenas y subidas después de la primera medición repetible. La meta es provisional.
5. **Semáforo.** 🔴 con fallo o insumo indispensable ausente y recuperación registrada. 🟡 con trabajo o evidencia pendiente. 🟢 cuando cada prueba del carril aplicable tiene comando, entorno y resultado. Separar controles del workspace, arranque GPU e inspección visual.

## Referencias de motores y mundos

- **Unreal Engine 5.** World Partition para fuentes de carga y celdas, y LWC para precisión. Nanite se estudia para el carril de geometría, Lumen para iluminación, y Virtual Shadow Maps para sombras. [World Partition](https://dev.epicgames.com/documentation/en-us/unreal-engine/world-partition-in-unreal-engine) · [Large World Coordinates](https://dev.epicgames.com/documentation/en-us/unreal-engine/large-world-coordinates-in-unreal-engine-5) · [Nanite](https://dev.epicgames.com/documentation/en-us/unreal-engine/nanite-virtualized-geometry-in-unreal-engine) · [Lumen](https://dev.epicgames.com/documentation/en-us/unreal-engine/lumen-technical-details-in-unreal-engine) · [Virtual Shadow Maps](https://dev.epicgames.com/documentation/en-us/unreal-engine/virtual-shadow-maps-in-unreal-engine)
- **Source 2 y Counter-Strike 2.** PBR, iluminación, partículas y audio al servicio de espacios legibles a altura humana. [Valve](https://www.counter-strike.net/cs2?l=spanish)
- **Rockstar y GTA V.** Referencia para la convivencia de ciudad y zona rural, rutas de distinto ritmo y continuidad a escala regional. [Rockstar Games](https://www.rockstargames.com/gta-online/guides/7772?section=b%22bleh)
- **Evolution Engine y Warframe.** Referencia para iluminación directa, sondas, reflejos locales, reutilización de sombras y atmósfera en un juego de acción. [Digital Extremes](https://forums.warframe.com/topic/1229889-the-enhanced-graphics-engine)
- **Unity y Godot.** Unity aporta una referencia de escenas aditivas para el port y Godot documenta los costes de precisión y cambio de origen. [Unity](https://docs.unity3d.com/6000.1/Documentation/ScriptReference/SceneManagement.LoadSceneMode.Additive.html) · [Godot](https://docs.godotengine.org/en/4.5/tutorials/physics/large_world_coordinates.html)
- **CRYENGINE.** Referencia para conservar terreno, vegetación e iluminación ambiental bajo perfiles de calidad. [Environment Editor de Crytek](https://www.cryengine.com/docs/static/engines/cryengine-5/categories/23756816/pages/56658466)
