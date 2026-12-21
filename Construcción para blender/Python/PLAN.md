# Plan de Python para personajes · 0.1 a 1.0

La [variante femenina de anime semirrealista](Femenina/Anime/Semirrealista/README.md) es el primer caso de trabajo. Las versiones identifican hitos de la biblioteca de personajes. El motor y los juegos llevan sus propias versiones.

| Versión | Estado | Qué se construye y por qué | Prueba para avanzar |
| --- | --- | --- | --- |
| 0.1 | Base comprobada | Importar la malla CC0 con UV y ojos, conservar la forma original y fijar cuatro cámaras. | Reabrir el estudio y comparar las vistas con todos los controles a cero. |
| 0.2 | Técnica comprobada, arte en revisión | Editar proporciones sin rehacer la malla. Separar pómulos, mentón, labios y comisuras. | Comparar las imágenes anterior y actual a cámara fija. Probar extremos, seguimiento de los ojos y presupuesto. Revisar el gesto en reposo. |
| 0.3 | Técnica comprobada con el perfil incluido, arte en revisión | Animar mirada, parpadeo, atención, sorpresa y sonrisa. | Medir el cierre frontal de ambos ojos y la vuelta al reposo. Revisar párpados, cejas y labios en tres cuartos. |
| 0.4 | Pendiente | Construir cabello por masas y mechones editables. | Girar la cabeza en ocho pasos. Revisar frente despejada, línea de implantación y nuca. |
| 0.5 | Pendiente | Separar color, sombras estilizadas y reflejos. | Comparar luz neutra, contraluz y luz lateral con exposición fija. Revisar que piel, ojos y cabello se distingan. |
| 0.6 | Pendiente | Integrar cuerpo, manos y articulaciones. | Comprobar unión del cuello, flexión del codo, agarre de un objeto y apoyo de pies. |
| 0.7 | Pendiente | Ajustar ropa y accesorios por capas. | Revisar hombros, cintura y rodillas al sentarse, girar y elevar brazos. |
| 0.8 | Pendiente | Preparar esqueleto, pesos y expresiones. | Reproducir reposo, marcha y giro sin deslizamiento de pies ni pérdida de volumen. |
| 0.9 | Pendiente | Exportar mallas, materiales y niveles de detalle hacia PlusD. | Medir triángulos, memoria y tiempo de cuadro. Comparar la misma pose en Blender y Vulkan. |
| 1.0 | Pendiente | Demostrar que la biblioteca se puede reutilizar. | Generar dos personajes distintos en una instalación limpia con fuentes documentadas. Repetir pruebas y registrar revisión artística. |

## Qué se aprende de cada revisión

1. Elegir una diferencia visible y escribir qué debería cambiar. Guardar el perfil, la versión de Blender y las vistas antes de editar.
2. Modificar un control por comparación. Usar la misma cámara, luz y pose. Conservar también las variantes descartadas en Salidas.
3. Ejecutar las pruebas del módulo. Registrar por separado el resultado técnico y el criterio artístico. Una preferencia se documenta con su motivo y el encuadre donde se aprecia.
4. Mantener los scripts comunes en Personajes. Guardar ajustes de estilo en su categoría y separar los parámetros privados de cada juego.

## Posible experimento de aprendizaje automático

Hoy las transformaciones siguen funciones explícitas. Si en el futuro hay suficientes comparaciones autorizadas, el primer experimento podría predecir qué perfil prefiere un artista entre dos variantes. Registrar identificador de base, valores de los controles, cámara, iluminación, elección, motivo y procedencia. Admitir empates y dibujos descartados.

Separar entrenamiento y evaluación por identidad del personaje. Evitar que distintas cámaras de la misma cabeza aparezcan en ambos grupos. Comparar la predicción con elegir siempre el perfil predeterminado y medir también cuánto tarda el artista en obtener una versión aceptable. Mantener la decisión final en manos del artista. Este experimento queda fuera de 0.2 y no usa datos privados de juegos.
