# World Life 0.2 — física rígida y apoyos

Autor del proyecto: Eddi Andreé Salazar Matos. Fecha: 2026-12-28.

## Contrato versionado

El laboratorio World Life Lab conserva exactamente su receta 0.1. El campo
opcional world_life.version vale 1 por defecto. Con version: 2 se utiliza el
solver convexo 3D de plusd-destruction, manteniendo los límites de 16 islas,
64 piezas por isla, 16 actores y 128 eventos recientes. No se han cambiado
el proyecto privado ni sus assets.

- Orientación por cuaternión, masa, inercia, gravedad, fricción, restitución,
  contactos SAT, varias subiteraciones y sueño existentes. Las mallas usan
  las poses y normales del solver; el jugador consulta la forma convexa y
  rayos verticales en vez de caminar sobre el AABB rotado.
- Una estructura 0.2 puede declarar support_strength, escala de resistencia
  de juego validada por el solver de apoyos. Los enlaces deben tocar caras
  con área positiva. No es ingeniería civil certificada.
- El actor puede declarar weight_n, fuerza vertical de juego separada de
  load (factor de impacto). Solo transmite carga donde la huella toca una
  cara superior intacta. Reparto por área de contacto sin duplicar peso,
  incluso entre islas. Al salir se elimina la fuerza, no el daño.
- El solver cuasiestático redistribuye su carga y conserva fatiga acumulada.
  El contacto localizado añade fatiga de juego; se permite como máximo
  un fallo de unión por tick, reaplicando el equilibrio antes del siguiente.
  Los fragmentos que pierden conectividad caen con el solver rígido.
- Los restos pueden recibir un impulso descentrado con masa e inercia;
  un contacto sostenido no lo repite cada tick. Contacto exacto al final
  del tick para restos rotados, no CCD convexo completo. Los restos chocan
  con las piezas intactas próximas de otras islas (hasta 64 obstáculos).
- El evento distingue impacto, sobrecarga y contacto asistido. Los eventos
  de apoyo pueden tener actor nulo porque la carga puede venir de varias
  fuentes. El estado físico mantiene su independencia de cámara.

## Evidencia reproducible

    cargo run --offline --no-default-features --features vulkan-preview --bin plusd-vulkan -- --inspect-project "projects/World Life 02 Lab"

480 ticks, cuatro segundos de simulación. En el laboratorio: plataforma
ligera, carga 500 unidades N de juego, 2/2 uniones intactas; plataforma
pesada, 55 000 unidades N de juego, fallos en ticks 28 y 29, 1 pieza
liberada que descansa en sus soportes físicos; muro, 12/12 piezas rotadas,
10 impulsos posteriores sobre restos, 7 fragmentos dormidos al final.
La reacción de la plataforma ligera iguala masa*gravedad + carga aplicada
dentro de error numérico de las pruebas. No se utiliza una animación de caída.

CPU HOST debug: 226 463 us para 480 ticks (0,472 ms/tick promedio) del
laboratorio, no latencia por cuadro de un mapa real. La prueba Vulkan
nativa presentó 96 cuadros a 1280x720 en RTX 3060 y guardó 24 capturas.
Estructura, formato y Clippy aprobados; ash 193/193 y WGPU 146/146.
14 pruebas específicas World Life (9 nuevas). La receta 0.1 conserva sus
2 eventos. VOID WORLD conserva sus 22 actores, 8 luces y capa voxel,
sin activar el contrato opcional. Registros en No incluye/World-Life-0.2.

## Límites y criterio de cierre

0.2 cierra la integración experimental de física de rotación, peso y apoyos,
no la madurez de un simulador civil ni un mapa completo: carga vertical
cuasiestática (sin flexión continua de toda la ciudad), actores aún
cinemáticos, colisiones dinámicas entre fragmentos dentro de cada isla,
cajas de autoría en este laboratorio, sin guardado de ruinas entre sesiones.
El siguiente corte 0.3 enlazará los rigs/colliders de Astra y Blender con
la escena real. VFX/audio avanzados y persistencia pertenecen a 0.4/0.5.
