# Revisiones del personaje

| Fecha | Evidencia | Decisión | Siguiente comprobación |
| --- | --- | --- | --- |
| 2026-11-13 | El usuario rechazó visualmente la primera figura procedural. En sus vistas se aprecian costuras en la unión de cadera y muslo, manos simplificadas y rostro sin estructura fina. | Usar las bases realista y estilizada CC0 de Blender Studio para estudiar anatomía y conservar topología y UV. Usar Python para repetir los ajustes, encuadres y exportaciones. | Comparar frente, perfil, espalda y cara, y elegir qué variante desarrollar primero. |
| 2026-11-13 | El usuario aportó un pin y una captura de Sasha. Se verificó el diseño de Kuvshinov de frente, perfil y espalda. | Usar los recortes y niveles del model sheet como entrada para las guías de Blender. Usar el retrato 3D para materiales. | Ajustar el rostro, el flequillo y la silueta en tres vistas. |
| 2026-11-13 | El primer retrato tapaba los ojos con el flequillo y separaba la gargantilla de la piel en perfil. | Aplanar el borde del flequillo, afinar los mechones y adaptar la gargantilla a la superficie del cuello. | Revisar parecido con luz neutra, forma de ojos y contorno del pelo. |
| 2026-11-13 | El usuario confirmó que la anatomía del retrato se aleja del diseño. | Volver al bloque de cabeza en arcilla y separar la verificación anatómica del acabado. | Medir frente y perfil y revisar profundidad de nariz, ojos, mandíbula y cuello en tres cuartos. |
| 2026-11-13 | El usuario pidió dar a la bóveda más volumen y construir la cabeza como pieza independiente. | Conservar la continuidad del cuello, ampliar el volumen posterior por secciones, redondear el mentón y añadir curvas de inspección. | Revisar la base nasal y la lectura de párpados y boca en el .blend. |
| 2026-11-13 | La revisión 03 dejaba tres sondas fuera de banda y podía medir la boca sobre el surco encima del labio. | Separar el ajuste nasal, labial y mandibular en una clave de detalle. Medir entre las dos orillas de la abertura y reunir reglas y código en `Construcción para blender/Python/Personajes/head/`. | Las nueve sondas pasan en la revisión 04. La base nasal y el ojo de perfil quedan cerca del límite. Revisar párpados y comisuras en tres cuartos y probar la deformación. |

## Estudio femenino semirrealista · revisión 03

Se eligió una base realista con tres claves de forma para revisar ojos, proyección nasal y mandíbula sin perder las UV. En tres cuartos el iris y la línea de pestañas ya acompañan la apertura. En la vista frontal la boca queda entreabierta y la mirada sigue rígida. Antes del cabello, probar cierre labial y parpadeo. Se revisaron también perfil y espalda. Ver [estudio](../../Construcción%20para%20blender/Python/Femenina/Anime/Semirrealista/README.md).

Para añadir una revisión, anota el perfil, la vista o pose, la zona concreta y el cambio observable que quieres ver. Ejemplo: en Anime, revisar en tres cuartos si la mandíbula y la nariz se leen con la luz de referencia. Conserva la captura anterior y la nueva al aprobar un ajuste.
