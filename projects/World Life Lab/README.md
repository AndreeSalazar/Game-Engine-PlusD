# World Life 0.1 — contrato de escena PlusD

Autor del proyecto: Eddi Andreé Salazar Matos. Fecha: 2026-12-28.

## Objetivo

La escena no depende de lo que mire el jugador. La simulación decide las
consecuencias; el render, las partículas y, posteriormente, el audio consumen
eventos. Se conserva el frente dinámico de Astra y el sistema de iluminación M02.
Los assets y la partida de VOID WORLD permanecen sin cambios.

## Contrato opcional

En un sector Costa, world_life contiene structures y actors. Cada estructura
tiene id estable, origin, material (masonry, stone, timber, steel), piezas
(center, half, anchored) y links entre índices de piezas. Cada actor tiene
id, start, end, half, period (segundos por trayecto) y load (peso de juego).
No se aceptan piezas solapadas o desconectadas, IDs repetidos, velocidades
fuera de presupuesto ni valores no finitos. Máximo 16 estructuras de 64
piezas cada una, 16 actores y 128 eventos recientes.

- Simulación a 120 Hz, acotada por el tiempo de cuadro del motor. La cámara
  solo elige las mallas visibles dentro de 96 m; sin reiniciar cuerpos.
- Contacto continuo de una caja móvil con la caja física de cada pieza,
  incluida detección entre cuadros y bloqueo de impactos repetidos por contacto.
- Energía de juego normalizada, 0.5 * load * velocidad^2 / 100, limitada
  a 8. No son fuerzas de ingeniería civil ni una simulación del peso estático.
- Fractura y gravedad reutilizan plusd-destruction; la superficie y el bloqueo
  del jugador leen las mismas cajas que se dibujan.
- Evento tipado por tick, actor, estructura, posición, material, intensidad
  y piezas desprendidas. Polvo/fibras solo cuando ocurre daño. El GPU recibe
  el efecto FractureBurst existente (un evento visible prioritario) y pequeñas
  partículas voxel en un carril independiente. La geometría se actualiza
  como máximo a 30 Hz, no a 120 Hz.
- Las piezas persisten durante la sesión, incluso si no hay malla residente.
  La persistencia en disco aún no está conectada.

## Laboratorio reproducible

    cargo run --offline --no-default-features --features vulkan-preview --bin plusd-vulkan -- --inspect-project "projects/World Life Lab"

En 480 ticks (4 s): estructura 1, actor ligero, 0/12 piezas desprendidas;
estructura 2, actor pesado, 12/12, evento tick 93; estructura 3, sin contacto,
0/12; suelo 4, impacto descendente, 2/2, evento tick 102. Las 14 piezas
desprendidas durmieron manteniendo colisión. Ensayo debug HOST de 30,148 us,
no un benchmark de GPU ni una escena final.

Verificado: estructura del repositorio; Clippy; 184 pruebas ash y 146 wgpu;
68 cuadros Vulkan nativo RTX 3060, 1280x720, sin error de salida. Se preservan
22 actores del frente de Astra, una capa voxel y ocho luces al inspeccionar
VOID WORLD. Evidencia local en No incluye/World-Life-0.1.

## Siguiente integración

Vincular el estado de los actores de Astra y los rigs de Blender a los
colliders y IDs (sin rutas duplicadas); usar el solver rígido 3D, apoyo y
cargas persistentes para edificios/suelos complejos; audio espacial y
múltiples VFX orgánicos simultáneos; guardar/restaurar ruinas y añadir
partición espacial, niveles de simulación y mediciones de memoria/CPU/GPU.
No activar en el mapa jugable antes de verificar estos contratos.
