# M43 - Reposo vivo de Rei

2026-12-31. Actuacion visual de reposo usando el rig Blender y el banco M42. No introduce modo de apuntado independiente ni modifica reglas, camara, entradas, trayectoria, acciones o mecanicas del juego.

- 193 poses del reposo durante 12.4 segundos, 115 articulaciones.
- Pecho: recorrido angular de 2.52 a 5.33 grados, desplazamiento de 12.7 a 33.2 mm.
- Hombros acompanados por flexion visual de brazos; manos conservadas byte por byte.
- Marcha M42, raiz, pelvis, piernas y cola de acciones conservadas; al menos 3,272,472 bytes protegidos.
- Continuidad de ciclo exacta, error maximo de articulacion 2.60e-7 m.
- Vulkan RTX 3060: dos recorridos de 240 cuadros desde marcha a reposo (60 capturas por caso). Sin VUID ni errores de sincronizacion observados. No es una prueba de rendimiento ni de apuntado separado.

Autor reproducible: tools/validation/author-reposo-vivo.py; datos y seleccion en el proyecto externo. M42 permanece disponible para regresar. Pendiente: sensacion manual, transiciones de direccion y un estado de enfoque visual separado si el juego lo necesita.
