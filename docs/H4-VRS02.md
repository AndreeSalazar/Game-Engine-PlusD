# H4-VRS02: VRS regional de dirección artística

Verde local: attachment VRS real, guardas artísticas, invalidación
conservadora y mejora medida. Amarillo: mapa dinámico de frecuencia,
humo y deformaciones reales. No promover a master.

## Contrato
PLUSD_VRS_PLANAR=region negocia pipeline + attachment features,
tamaño 16x16 dentro de límites, formato R8_UINT con soporte de
shading-rate attachment, 2x2/sample1 enumerado. Si falta soporte,
fallback 1x1. Pipeline planar base 1x1 KEEP/REPLACE y flag
RENDERING_FRAGMENT_SHADING_RATE_ATTACHMENT_KHR. Dynamic rendering
adjunta imagen en layout FRAGMENT_SHADING_RATE_ATTACHMENT_OPTIMAL_KHR.
Upload transfiere una sola vez y espera; barrera COPY/WRITE ->
FRAGMENT_SHADING_RATE_ATTACHMENT/READ. Ningún otro pase usa esa imagen.
Máscara externa explícita PLUSD_VRS_REGION_MASK, bytes exactos de
ceil(ancho planar/16) x ceil(alto planar/16): 0=1x1, 5=2x2.
No máscaras negativas, inválidas, tamaños incorrectos ni 4x4.
Erosión 3x3 protege una tesela alrededor de toda frontera; tamaño
planar real 960x540 a salida 1080p, máscara 60x34=2040 bytes.
Máscara de autor candidata: 1046 coarse, 994 full (51.27% coarse).
No se infiere la frecuencia de píxel ni se afirma que toda región
artística sea segura para todos los fondos; debe medirse.

Pin de cámara exacta y generación/identidad de mallas al primer
cuadro. Primer cuadro 1x1. Requiere casters elegibles, no ventanas
de índices dinámicas ni efectos de fractura/eyes. Si cambia cámara,
reloj, actor, daylight o invalidación del historial por luz local,
revoca attachment de forma permanente para esta instancia de escena.
No rearmar con historia obsoleta. Se verificó primera corrida con
reloj de pared: ancló y revocó al cuadro siguiente (correcto).
Piloto controlado con reloj de shader fijo PLUSD_COMPARAR_PASEO=1.
En juego dinámico normal esta ruta puede abstenerse; siguiente
clasificador/máscara válida por frame, no fingir adaptación continua.

## RTX3060, 1080p, capturas nativas
54 capturas estáticas (9 por modo A1/B1/B2/A2/full2x2/inválido);
72 de eventos (36 control +36 regional). Validación Vulkan y
sincronización solicitadas, sin VUID/errores observados.
A/A y B/B 18 662 400/18 662 400 exactos. Archivo inválido
18 662 400/18 662 400 exacto al 1x1 (se revoca/admite fallback).
Regional vs apagado: 18,660,864/18,662,400
exactos (99.991770%),
max1 RGB8. Full2x2 vs apagado 18,658,570
exactos de misma cuenta, max1. En esta luz fija ambos cambios
muy pequeños; no comparar con H4-VRS01 de luces dinámicas para
declarar que toda la diferencia se debe a la máscara.
Al cambiar luz en cuadro 4 se revocó el attachment y no rearmó;
cuadros 4..35 frente al control: máx1 RGB8
(66,355,188/66,355,200 exactos).
No test del humo con VRS activo sobre sus partículas, permanecen 1x1.

## Rendimiento y VRAM separados
A/B/B/A 361 cuadros, 120 calientes, 240 intervalos, IMMEDIATE.
Planar profile .543475/.561600 ms -> .390825/.485475 ms,
media 0.552538->0.438150 ms, reducción observada 20.70%.
FPS 95.14/95.12 -> 97.01/97.22, media 95.130->97.115,
+2.09% en piloto, no promesa global. Intervalos tarde
28 ->21; no examen formal 60Hz. No equiparar con 66% de todo el
reflejo VRS01; aquí se protege casi mitad de teselas.
VRAM rastreada heap0 218821632 ->218825728 B (+4096 B);
heaps 1/2 iguales. 36/36 y 38/38 alloc/free, sin fuga observada.
243 pruebas Rust, una previa ignorada, Clippy, formato, estructura y Release.
Master y arte oficial intactos, no push.

Siguiente: clasificador GPU de frecuencia con guías de profundidad
y movimiento, mapa actual/revocable; pruebas separadas para humo
y deformación de color preservando bordes y profundidad. No aplicar
VRS de forma ciega a partículas/G-buffer. Para efectos distorsivos,
el shader define la deformación y el rate controla coste.
Reproducción tools/validation/vrs-region-qa.py EXE FIXTURE SALIDA.
