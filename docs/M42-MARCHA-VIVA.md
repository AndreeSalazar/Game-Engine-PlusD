# M42 - Marcha viva de Rei

2026-12-31. Banco de animacion autorado con el rig de Blender existente. Solo cambia la marcha con objeto equipado: contrarrotacion de pecho, hombros, flexion de brazos y contrapeso de cabeza. Sin cambios en el motor, reglas de juego, reloj, camara, raiz, piernas ni otras poses.

- 115 articulaciones, 34,718 vertices; 25 muestras de marcha en 0.425 s.
- Rango angular de pecho: 15.58 a 27.51 grados; cabeza: 8.24 a 12.55 grados.
- Traslacion de pecho: 0.0752 a 0.1104 m; manos izquierda/derecha: 0.0710/0.0740 a 0.1163/0.1139 m.
- 3,998,232 bytes protegidos exactos; cola de reposo/acciones identica.
- Error maximo de continuidad de matrices: 8.35e-7; error numerico del par de manos: 2.08e-7 m.
- Vulkan: dos ejecuciones de 120 pasos/capturas en Patio, misma entrada de marcha, sin errores de validacion. Comparacion de imagenes y video silencioso de un segundo a 60 FPS. No es benchmark ni certificacion perceptual de todas las transiciones.

M40 se conserva para reversibilidad. La seleccion de M42 reside en el proyecto del juego, no en PlusD. Generador reproducible: tools/validation/author-marcha-viva.py. Quedan por validar sensacion manual, cambios de direccion y otras marchas de arsenal.
