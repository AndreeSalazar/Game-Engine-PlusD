# VFX procedural: resonancia opcional M22

## Contrato y carriles

Blender es el taller de autoria: modelo articulado (nucleo y seis partes), previsualizacion y controles visuales. PlusD consume la geometria, dos clips de efectos y el perfil de arte, no ejecuta Blender en runtime. El sector habilita `outbreak.resonance` explicitamente. Las escenas que no lo declaran mantienen el comportamiento anterior. El modo `visual` es optativo y versionado; el perfil anterior sigue disponible para A/B.

- Entrada: formato PLSPUL01, siete partes, maximo 20 000 vertices y 110 000 indices; lectura acotada, componentes finitos e indices validos.
- Simulacion: carga, descarga, recuperacion y pausa del encuentro; cobertura y resistencia pertenecen al contrato de juego. Caida con el ragdoll existente.
- Nacimiento de restos: erosion en coordenadas de reposo, muestreo de triangulos de la pose deformada (maximo 72 muestras por infectado), interpolacion al instante de nacimiento y congelacion de posicion/velocidad. Tres modos artisticos. El render no redefine el nacimiento en cada subida.
- Perfil visual v1: rays (32..128), ray_length (0.2..2.0), ray_width (0.005..0.04), arc_width (0.01..0.05), jitter (0..0.5), warmth (0..1), debris_scale (0.75..2). Las ondas anteriores se reemplazan por cintas finas fragmentadas y una corona de trazos radiales cuando el perfil esta presente.
- Dueno: src/vulkan/coast/outbreak/resonance, integrado por Mission. El plan de assets conoce los tres archivos de geometria/audio. No depende de Blender ni Houdini al jugar.
- El taller y los assets privados del juego no se incluyen en el repositorio del motor.

## Referencias de tecnica (no dependencias)

- [SideFX Debris Source](https://www.sidefx.com/docs/houdini/nodes/sop/debrissource.html): puntos de emision asociados a geometria que se separa.
- [SideFX POP Source](https://www.sidefx.com/docs/houdini/nodes/dop/popsource.html): nacimiento de particulas y presupuesto.
- [SideFX Houdini Procedural RBD](https://www.sidefx.com/docs/houdini/solaris/houdini_rbd_procedural.html): separar transformaciones/estado de reposo y simulacion.

No se implementa un solucionador RBD/VDB completo; el perfil es un VFX estilizado y acotado en tiempo real. Las referencias sirven de criterio tecnico, no de equivalencia con Houdini ni de certificacion AAA.

## Verificacion local

Piloto M22 6c072fc: 183 pruebas de aplicacion, 82 pruebas backend (una ignorada previa), Clippy y estructura. Escena de laboratorio: 4 bajas, los tres modos, cuatro ragdolls, Vulkan fisico RTX 3060. Tres capturas 1080p y una 720p. El acabado nuevo introduce una prueba mas (184), valida limites, finitud e indices de la geometria. Segunda variante: capturas 1080p en cuadros 288, 340, 530, con las cuatro bajas, tres modos y cuatro ragdolls en cada ejecucion; sin VUID ni errores de validacion observados. Tasas cortas con validacion 52.58, 56.27 y 57.22 FPS, no son un examen de rendimiento global. El lanzador oficial completo 24 cuadros sin modificar el checkpoint; pruebas del juego 15/15, catalogo 1209 enlaces y export --check correcto. Pendiente examen largo sin capturas, superficies/oclusiones de VFX, audio interactivo y revision visual de jugabilidad.