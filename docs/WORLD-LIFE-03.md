# World Life 0.3 — criatura individual, skin y masa

Autor: Eddi Andreé Salazar Matos. Fecha: 2026-12-28.

## Contrato de escena

world_life.version: 3 acepta una criatura animada en kaiju y no acepta
actors legados dentro del mismo sector. La escena apunta a un GLB local
relativo y contenido en su directorio. No introduce reglas de VOID WORLD
en PlusD. Las recetas 0.1/0.2 permanecen activas como antes.

kaiju declara id, file, clip, origin (posición de la base del modelo),
travel (desplazamiento cinemático autorizado por la escena), period,
mass_tonnes y support_fraction. La masa es autoría de juego, no se deduce
de la altura ni se confunde con volumen. Se valida el modelo y la ruta,
y se limita a 300 000 vértices, 64 huesos/proxies y 512 nodos.

- Carga el GLB compartido de Blender sin reexportar el original. Importa
  las mallas vinculadas a una sola piel, las pistas de traslación,
  rotación y escala por eje. Incluye STEP y LINEAR. La importación normal
  continúa con sus restricciones anteriores.
- Actualiza las envolventes de los huesos con los mismos datos de pose
  que deforma la piel; 120 Hz independientes de la cámara. El render
  actualiza la malla real y sus normales como máximo a 15 Hz de poses
  durante este laboratorio de HOST + Vulkan. No es todavía el skinning
  optimizado de producción en GPU.
- Las colisiones de las criaturas son proxies AABB por hueso, NO mallas
  triangulares exactas, ni cuerpo rígido articulado con peso real de cada
  articulación. El jugador y los fragmentos consultan estos proxies.
  Solo se aplica un impacto de criatura por estructura y tick; los
  contactos y los escombros se desduplican. El impulso de escombro toma
  dirección/velocidad de la pose y masa de juego acotada.
- Masa real de lore en toneladas, peso bruto m*9.81, fracción efectiva
  de sustentación en [0,1], y escala explícita de fuerza de juego 0.001
  para el solver existente. El contacto inferior debe estar próximo a
  una superficie superior; reparte la fuerza entre superficies en
  proporción al área, sin multiplicar el peso por cada hueso.
- support_fraction es un parámetro de autoría para caminar, flotación o
  suspensión. No es una solución hidrodinámica ni modelo físico de vuelo.
  El actor sigue siendo cinemático y no persigue al jugador.

## Corte validado

Cuatro laboratorios privados independientes, no se reproducen sus GLB
en el repositorio de motor. Cada copia coincide con su hash aprobado;
60/60 hashes originales verificados, cuatro poses animadas completas
dentro de las envolventes combinadas, 480 ticks por individuo y 36 cuadros
Vulkan nativos por individuo en RTX 3060 (144 cuadros confirmados).
Pruebas de estructura y Clippy, 195/195 ash y 147/147 WGPU.
Se conserva VOID WORLD con sus 22 actores de Astra, 8 luces y la capa
voxel. No se habilita la versión 0.3 en la partida original.

## Próximas etapas

0.4: consumir los eventos existentes con VFX y audio espacial;
0.5: persistencia en disco. Antes de llevar a un mapa completo, validar
navegación, contacto de múltiples criaturas simultáneas, colisión fina,
materiales/sombras y skinning de producción, además de coste real por cuadro.
