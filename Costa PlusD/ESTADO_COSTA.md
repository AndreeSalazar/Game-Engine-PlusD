# Estado del recorrido de costa en PlusD

Entrada nativa: `tools/Costa.cmd` abre la muestra de agua y boyas. `tools/Mandy.cmd` abre el atuendo 0 de cs_mandy en un punto de exhibición de Costa12. Las flechas orbitan alrededor del personaje y W/S cambian la distancia. tools/Leonida.cmd abre el relieve general PAMH con Mandy. WASD desplaza al personaje sobre los triángulos del terreno y las flechas orbitan la cámara. Los tres visores usan Vulkan mediante ash.

| Grupo | Dueño o código reutilizable | Estado en el visor nativo y prueba pendiente |
| --- | --- | --- |
| 1. Terreno y fondo | plusd-terrain, examples/coast | Recorte PAMH y superficie de agua dibujados. Validar continuidad del relieve entre recortes al desplazarse. |
| 2. Objetos y colocaciones | HOST, examples/coast, plusd-vulkan | Dos boyas situadas por coordenadas de mapa. Faltan casa, muelle, árboles y edificios del recorrido, con colisiones donde sean accesibles. |
| 3. Materiales | plusd-assets, plusd-vulkan | La vista de los objetos y Mandy interpola color base por vértice. Introducir UV, muestreo por píxel, normales, rugosidad y transparencia por material. Validar piel, pelo, hojas y cristal. |
| 4. Luz y atmósfera | plusd-vulkan, plusd-shadow | Sol, cielo procedural y atenuación por nubes. Falta integrar sombras proyectadas por objetos y ocupantes con el pase nativo. |
| 5. Agua y reflejos | plusd-vulkan | Ondas, profundidad aproximada, espuma y reflejo del cielo. Validar refracción y reflejos de geometría al mover la cámara. |
| 6. Lancha | HOST, plusd-assets, plusd-vulkan | Identificar un casco navegable, importar sus materiales y comprobar asientos, motores, volante y escala. La boya es un objeto de navegación estático. |
| 7. Personajes y animación | plusd-assets, plusd-animation, examples/coast | Mandy reproduce la marcha con deformación por huesos en ash; el pelo sigue la cabeza con oscilación de puntas. El HOST conserva también el clip de reposo. Faltan transiciones jugables, expresiones, Jason y un segundo NPC. |
| 8. Interacción y navegación | plusd-game, plusd-scene | Control del actor sobre el relieve disponible en Leonida. Pendientes peldaños, puerta, embarque, flotación, colisión y estela. Criterio: completar porche, muelle y giro en lancha con ocupantes anclados. |
| 9. Cámara | plusd-scene, plusd-window, examples/vulkan_demo | Vista libre y órbita alrededor del actor con acercamiento. Falta seguimiento de un actor móvil y evitar obstáculos. |
| 10. Sectores | src/world_stream.rs, plusd-visibility, Kernel-GPU | Hay índices de colocaciones y otras rutas de terreno en el motor. El visor ash abre un sector fijo. Probar carga, descarga y reutilización de recursos al cruzar una celda. |
| 11. Imagen final | plusd-vulkan, GLSL de escena | Hay bruma y filtrado de ondas. Medir coste por pase y revisar aliasing, exposición, sombras y parpadeo con un recorrido reproducible. |
| 12. Secuencia jugable | plusd-audio, plusd-ui, plusd-game | Conectar sonido ambiente y pasos, objetivos, diálogo, subtítulos y minimapa con el recorrido. Verificar sincronía durante el paseo y el embarque. |

## Prueba de cierre

Jason sale de la casa, llega al muelle y pasa junto a los NPC. La cámara conserva contacto visual en los escalones y la baranda. Desde la costa se ven edificios, vegetación y sus reflejos. Para la extensión en lancha, comprobar embarque, estela en un giro y cruce de sector. Registrar vídeo, tiempos de cuadro, memoria y errores de validación. La presentación de la muestra de Mandy valida carga, dibujo y cámara de inspección; la prueba de cierre sigue pendiente.
