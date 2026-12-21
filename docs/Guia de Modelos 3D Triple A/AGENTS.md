# Trabajo de personajes en Blender

Lee [README.md](README.md), [Anatomía](Referencias/ANATOMIA.md) y el perfil elegido antes de editar. Esta carpeta conserva el flujo reutilizable para cualquier colaborador o asistente.

- Trata las proporciones y los materiales como decisiones revisables. Registra el cambio pedido, la vista que lo muestra y el parámetro o región que cambiaste en [REVISIONES.md](REVISIONES.md).
- Mantén la biblioteca original en `Referencias/`. Usa `Construcción para blender/Python/Personajes/preparar.py` para generar estudios en `Salidas/`. Guarda el trabajo manual en una copia del .blend antes de regenerar.
- Si un cambio altera un volumen, comprueba frente, perfil y espalda. Revisa ojos, nariz, boca y mandíbula desde tres cuartos. Comprueba que manos y pies conservan sus articulaciones, y que la subdivisión no oculta intersecciones.
- Para la cabeza de Sasha, lee [la guía de anatomía y medición](../../Construcción%20para%20blender/Python/Personajes/head/README.md). Compara en arcilla con cámaras fijas y mide los hitos visibles. Anota qué volúmenes están ocultos por el pelo en la referencia y cómo los resolviste. El visto bueno de anatomía habilita pelo, maquillaje y materiales.
- Usa las fichas de `Femenina/` para guardar decisiones por estilo. Las tres fichas representan personajes adultos. Para el perfil de glamur, prueba la silueta en pose neutra y trabaja después pose, vestuario e iluminación editorial.
- Conserva las UV y la topología de la base mientras siga siendo apta. Comprueba pesos con flexión de hombros, codos, caderas, rodillas y dedos cuando haya rig. Registra el presupuesto de malla y texturas al integrar en PlusD.
- Guarda código, perfiles y notas reproducibles en Git. Las descargas, los .blend generados y los renders son locales. Registra procedencia y licencia antes de incorporar nuevos recursos.
