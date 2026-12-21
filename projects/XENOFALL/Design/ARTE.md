# XENOFALL · Del dibujo al modelo anime

La [portada](../Assets/UI/title.png) fija el aspecto del personaje y el [andén](../Assets/Scenes/platform.png) define la luz del entorno. Son ilustraciones 2D. El objetivo para Blender y Vulkan es que una misma figura conserve su identidad al girar, cambiar de luz y moverse.

## Rasgos que deben sobrevivir al cambio de cámara

| Referencia | Decisión para el modelo | Cómo comprobarla |
| --- | --- | --- |
| Pelo azul oscuro con un mechón rojo | Separar flequillo, laterales y nuca en masas con puntas definidas. Fijar el mechón a la cabeza. | Al girar, el rojo sigue el mismo lado del rostro y deja leer la mirada. |
| Ojos ámbar, ceja marcada y nariz de trazo breve | Modelar los párpados y controlar la sombra de la nariz por separado. | Verificar perfil, tres cuartos y cierre completo de ambos ojos. |
| Chaqueta naranja sobre cuello oscuro | Dar volumen al cuello y a los pliegues grandes. Reservar el detalle fino para planos cercanos. | Reducir la imagen a una miniatura y comprobar si se distinguen mandíbula, hombro y brazo. |
| Metal frío, lluvia y luces de señal | Probar dos bandas de sombra, brillo localizado y un borde cian en las superficies expuestas. | Alternar luz neutra y luz del andén. Evitar que el reflejo borre los ojos o que el contorno parpadee. |
| Ojo violeta de los drones | Separar carcasa y núcleo. Asociar el punto de impacto al núcleo. | Al mover el dron, la zona válida debe acompañar al ojo. |

## Orden de construcción propuesto

- [x] Guardar la portada y el fondo usados por la ronda jugable.
- [ ] Preparar vistas frontal, lateral, posterior y tres cuartos con la misma altura de ojos y hombros. Marcar las partes que la portada oculta como decisiones pendientes.
- [ ] Construir un busto en Blender. Comparar primero la silueta en gris, después añadir materiales y contorno.
- [ ] Probar parpadeo, giro de cabeza y elevación del brazo. Revisar penetraciones entre pelo, cara, cuello y hombro.
- [ ] Llevar una pose al visor Vulkan y compararla con Blender a igual encuadre. Registrar las diferencias de color y sombra.
- [ ] Probar un dron independiente sobre una versión limpia del andén antes de sustituir los cinco objetivos fijos.

Guardar las capturas de comparación fuera del contenido del juego. Cuando el visor pueda cargar el primer modelo, incorporar la exportación a `Assets/Models/` con su procedencia, escala y prueba de carga. Consultar las [reglas de contenido](../../../docs/ASSET-LICENSING.md).
