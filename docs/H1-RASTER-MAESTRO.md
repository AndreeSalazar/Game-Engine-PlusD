# H1 - Raster cinematografico/PBR: examen maestro
Autor y direccion: Eddi Andree Salazar Matos, 30 diciembre 2026.
Objetivo: calidad artistica AAA de una escena propia, raster Vulkan a 1080p/60 como objetivo medible, sin exigir RT/PT completo ni copiar assets. Caracter voxel de VOID WORLD inalterado. Las tecnicas se evalúan por su contribucion, no por marca. Mantener el Loader como carril separado e integrar recursos por contratos.

## Referencias primarias estudiadas
- Santa Monica Studio, [Evolving Our Tech](https://sms.playstation.com/stories/evolving-our-tech-building-powerful-and-unique-game-talented-creatives): PBR y luz de personajes para una estetica creible, camara continua. No atribuir el aspecto de la escena al RT.
- Josh Hobson (Sony Santa Monica), [The Indirect Lighting Pipeline of God of War, GDC 2019](https://gdcvault.com/play/1026323/): volumen de irradiancia unificado para entorno, personajes/volumetricos, baker GPU para iteracion del artista. Adaptar el contrato de informacion compartida, no copiar implementacion propietaria.
- Fabian Bauer (Rockstar North), [Creating the Atmospheric World of Red Dead Redemption 2, SIGGRAPH 2019](https://advances.realtimerendering.com/s2019/): jerarquia cielo, nubes, niebla, dispersion/transmitancia, mapas de reflejo y rejilla de sondas; coordinar informacion y control artistico.
- Sean Feeley (Sony Santa Monica), [Interactive Wind and Vegetation in God of War, SIGGRAPH 2019](https://advances.realtimerendering.com/s2019/): viento espacial, interaccion, LOD y proxies de sombra, rechazar enfoques fallidos.
- Sebastien Lagarde, [Physically based wet surfaces 3a](https://seblagarde.wordpress.com/2013/03/19/water-drop-3a-physically-based-wet-surfaces/) y [3b](https://seblagarde.wordpress.com/2013/04/14/water-drop-3b-physically-based-wet-surfaces/): distinguir pelicula de agua y material poroso; ajustar rugosidad y difuso por material, no aplicar mojado universal.
- Frostbite, [Stochastic Screen-Space Reflections, SIGGRAPH 2015](https://advances.realtimerendering.com/s2015/): tratar rugosidad y normales, confianza y estabilidad temporal; en PlusD cualquier mejora debe pasar sus propios presupuestos y controles.

Estas referencias informan un diseño propio. No se atribuye el objetivo 60 FPS ni cada algoritmo de PlusD a esos juegos. No usar GTA VI como referencia de presupuesto.

## Semaforo de 32 controles (no equivale a porcentaje)
Verde local = evidencia delimitada y reproducible. Amarillo = existe base, pendiente de prueba combinada; pendiente = nuevo trabajo. Ninguna casilla declara equivalencia AAA. Asociar cada hito a commit/fixture/hash/resultados y conservar control anterior. Etiquetas H1.Mxx no reemplazan puertas C01-C10 ni H2-H7.

| ID | Contrato | Examen de salida | Estado inicial |
| --- | --- | --- | --- |
| M01 | Espacio lineal, sRGB, HDR, tono | Carta valores conocidos, no doble gamma; HDR finito y negro legible | Amarillo |
| M02 | Carta PBR albedo/metal/rugosidad | Superficies mate, metal, dieléctrico y espejo, dia/noche; comparar referencia offline | Amarillo |
| M03 | Conservacion de energia | Balance de lóbulo difuso/especular, evitar sumar entorno y SSR sin ponderar | Amarillo |
| M04 | Normales/tangentes/UV | UV espejo, degenerado, discontinuidades, malla rotada; no brillos inventados | Amarillo |
| M05 | Mips y anisotropia | Barrido distancia/angulo, texels finos sin parpadeo ni perdida de detalle voxel | Amarillo |
| M06 | Atlas y bordes de tiles | Padding de todos mips, sin fuga entre tiles ni costuras | Amarillo |
| M07 | Materiales de personaje | Piel, tela, cabello, metal, ojos; separacion de material y luz | Amarillo |
| M08 | Emisivos | Color HDR calibrado, no confundir bloom con iluminacion | Amarillo |
| M09 | Material mojado y seco | Porosidad, pelicula, refugio, lluvia y transicion; preservar acabado autorado | Amarillo |
| M10 | Ondulacion/lluvia | Fase estable, huella de pixel, angulos y distancias; sin ruido temporal | Amarillo |
| M11 | SSR identidad/validez | Cara vertical del atlas no receptora debe poder ser fuente valida; rechazar autorreflejo y superficies no admitidas | Verde local piloto optativo |
| M12 | SSR confianza y bordes | Rechazo de desoclusiones, pantalla y espesor, fallback ambiente suave | Amarillo |
| M13 | Reflejos planares y agua | Identidad de cámara, agua a varias distancias, evita duplicar fuente de reflejo | Amarillo |
| M14 | Sondas/reflejo fuera de pantalla | Conservar información de mundo fuera de la cámara; sin luz que desaparece al girar | Amarillo |
| M15 | Sombras direccionales | Cascadas coherentes, sesgo, penumbra, bordes estables y contacto | Amarillo |
| M16 | Sombras locales | Luces cerca/lejos, objetos nuevos y oclusion; presupuesto por relevancia | Amarillo |
| M17 | Oclusion ambiental/contacto | No duplicar oscurecimiento ni AO en cielo; personaje/detalle conservados | Amarillo |
| M18 | Irradiancia indirecta | Materiales de colores y cambio dia/noche; entorno, personaje y aire coherentes | Amarillo |
| M19 | Sondas y transiciones | Blend sin salto de exposicion, normal y ubicación; invalidar datos obsoletos | Amarillo |
| M20 | Cielo y exposicion | Dia/noche, interior/exterior y nubes; tolerancia visual y adaptacion controlada | Amarillo |
| M21 | Niebla y atmosfera | Extincion y dispersion finitas, luces coherentes con reflejo y cielo | Amarillo |
| M22 | Lluvia bajo cobertura | Techo/calles/interior, iluminacion y sonido consistentes; no lluvia infinita interior | Amarillo |
| M23 | Vidrio y translucencia | IOR, profundidad, humo delante/detras, dos capas y fallback claro | Amarillo |
| M24 | Humo, polvo y chispas | Coste por pantalla, no reemplazar profundidad real con transparencia opaca | Amarillo |
| M25 | Vegetacion/viento | Deformacion acotada, proxies de sombra, LOD y ausencia de pops | Amarillo |
| M26 | Movimiento/personajes | Matrices anteriores validas, animacion 24 Hz artistica sobre render 60 Hz, enemigos configurables | Amarillo |
| M27 | Temporal y camara | A/A, giro, cortes, cambio de luz, zoom y TP; no fantasmas indebidos | Amarillo |
| M28 | Objetos dinamicos y fracturas | Actores y materiales agregados, reflejos/sombra no pierden objetos, IDs y vallas validos | Amarillo |
| M29 | Escalabilidad raster | Basico, medio, alto, 720p/1080p; VRS/LOD solo donde conserva calidad | Amarillo |
| M30 | Presupuesto CPU/GPU/VRAM | C06-U/S, p50/p95/p99 y coste de cada pase; no subir clocks ni saturar VRAM | Amarillo |
| M31 | Cartas y escenas heterogeneas | Costa, Encuentro lluvioso, S17, Aurora/Q-17 y Nieves; referencia visual y control A/A/B | Pendiente global |
| M32 | Cierre y promocion | Pruebas regresivas, validacion Vulkan, 30 min, usuario/artista; publicar perfiles solo tras prueba fisica | Pendiente global |

## Orden de ejecucion
1. M09-M12: reproducir lluvia y reflejos reportados, separar fuente/rugosidad/validez y no cambiar raster normal sin evidencia.
2. M01-M08 y M15-M17: carta PBR con materiales, sombras, nuevos objetos, dos horas y varias distancias; conservar apariencia autorada.
3. M18-M22: compartir luz del entorno con atmosfera y personajes; evitar pasar datos duplicados.
4. M13-M14/M23-M28: agua, vidrio, humo, viento y transiciones. Reutilizar recursos y temporal con invalidacion.
5. M29-M32: perfil por calidad, 1080p/60, hardware adicional y sesion sostenida. Vincular L08-L10 y C01-C10 sin mezclar sus resultados.

## M11.01 - reflejo de cara atlas, resultado 30 diciembre
El SSR de pavimento limitaba cualquier fuente 437 aun cuando no fuera un
receptor de reflejos. La prueba inicial con pared wet=false no ejercia
ese caso: voxels.rs asigna material 9 a la pared ordinaria y 437 a las
caras high con wet=true. La cara vertical 437 puede tener acabado
autoradamente recubierto pero no ser receptora SSR (mask cero).
No confundir "no receptor" con material fisicamente seco.

Diagnosticos optativos PLUSD_SHADOW_STAGE=reflections-atlas (47) y
reflections-atlas-mask (48). El segundo indica confianza de la superficie
alcanzada; la primera muestra aporte HDR comprimido. El raster normal,
historial, recorrido de rayo de 48 pasos y otros consumidores conservan
el criterio previo. Solo admitir en el diagnostico fuente 437 con
abs(mask)<0.12 y cara aproximadamente vertical (abs(dot(n,up))<=0.35);
mantener rechazo de cercania y cara no enfrentada. El HDR de entrada es
previo a composicion, no agregar recursion. No prueba material seco ni
proporcion energetica ideal; M03/M12 siguen abiertos.

RTX3060, Vulkan 1.4.341, 720p high, 24 cuadros por captura y validacion
solicitada, 14 ejecuciones sin VUID/error observado:
- Encuentro lluvia real QA: 6 capturas, mascara nueva 0/921600.
- Pared laboratorio material 9: 4 capturas, mascara 0/921600, el reflejo
  ya existia en legacy.
- Pared laboratorio 437: 4 capturas, 20.342/921.600 pixeles de mascara
  no cero (todos >=16 RGB8), max 255; aportacion de la pared visible en
  candidato y ausente en legacy. El personaje y pared visibles no se
  modifican. Clima dinamico: no afirmar equivalencia binaria A/A.
  No concluye que el defecto reportado por Eddi corresponda a M11.
- Backend 82 + app 180, Clippy, Release. No benchmark FPS activo.

Evidencia: No incluye/H1-RASTER-01/{Captures,Wall,Wall437}/summary.json,
PNG y logs respectivos. El banco copia un Encuentro QA local, crea un
suelo y una pared voxel sencillos, no modifica originales. Proxima
puerta: ensayo con camara en movimiento/1080p, validacion de
presupuesto, activar via opcion normal solo cuando se mida, no promocion
por una imagen. M11 verde local de diagnostico, H1 no cerrado.
- SHA256 Captures/summary.json: 46D34F6791BB1386BB215E9FAE0F5D2C40BB1BDC7373FB0A8999F3C38B5F9C64
- SHA256 Wall/summary.json: 9473E22717AA9E937A0F5BACF622D3BD6984A8DF1221513B9F0C9EC82E327A99
- SHA256 Wall437/summary.json: F6E6C2FB5CDED6D9843E309F7532C4E42650DEC0977BA2CACBC0F2C7B3C77B8A

## M11.02 - 1080p, movimiento y opcion raster (30 diciembre 2026)
PLUSD_WET_ATLAS_REFLECTIONS=1 solo habilita el candidato de cara vertical 437
en composicion normal, sin cambiar otros modos ni el numero maximo de pasos.
Bit 21 entero de oldLens.y separado de flags de rebote, PCF, cobertura y
cache; se omite cuando night_vision_amount>0 para conservar la fraccion
de vision nocturna. No se modifica la politica de IOR ni la cantidad
de energia; M03 y M12 permanecen abiertos. No promocionar por defecto.

RTX3060, 1920x1080 high raster, dos bancos (pared 437 controlada y Encuentro
lluvioso), 48 cuadros por toma, 12 PNG por corrida A/B/A2/Mask; 96 PNG
con validacion solicitada, sin VUID/errores observados. Entrada replay
fija; camara avanza 42 cuadros, lluvia dinamica no bit-exacta.
Muestra espacial cada 8 pixeles en cuadros 0/20/40 (32.400 por imagen).
Pared: 320/476/546 muestras de impactos nuevos; diferencia media RGB8
A/B en la mascara 2.479/2.378/2.858 vs control A/A2 0.017/.370/.894.
Fuera de mascara A/B .239/1.242/1.395 vs A/A2 .029/.436/.475.
Encuentro: mascara 0/0/0, ninguna recuperacion demostrada, residuo
temporal fuera de mascara. No afirmar equivalencia global ni correccion
del defecto especifico reportado por Eddi.

Medicion separada 1080p IMMEDIATE 120 calientes+240 muestras, A/B/B/A:
| Banco | FPS A1/A2 | FPS B1/B2 | p95 A1/A2 ms | p95 B1/B2 ms |
| --- | --- | --- | --- | --- |
| Pared 437 | 63.59/73.86 | 68.25/74.71 | 17.416/17.374 | 17.465/17.431 |
| Encuentro | 64.56/71.85 | 69.90/63.85 | 17.185/17.907 | 17.424/17.843 |

Gran variacion entre pasadas, sin mejora global ni empeoramiento
concluyente por esta serie; C06-S estricto no aprobado. Se conserva
opcion explicita, desactivada por defecto. Repetir con 3x3600 y escenas
heterogeneas antes de promocion.

Prueba NW: copia de pared con night_vision=true, vision activa desde
arranque, tres tomas A/B/A2 con 24 cuadros y validacion. En 32.400
muestras, MAE RGB8 A/B .503 y A/A2 .353 (lluvia); no prueba igualdad
binaria. El CPU garantiza que no publica bit 21 mientras NW activo.
82 backend, 180 app, fmt, Clippy y Release. No se altera partida oficial.

Reproducir: tools/validation/render/wet_atlas_1080.ps1 -Exe RUTA_EXE
-WallProject RUTA_QA_PARED437 -RainProject RUTA_QA_ENCUENTRO
-Output RUTA_NUEVA. Evidencia No incluye/H1-RASTER-02/Runtime
(runs.json, metrics.json), NightVision/summary.json y PNG/logs.
Siguiente M09-M10: distinguir porosidad/recubrimiento de lluvia activa
y filtrar ondas subpixel, preservando el acabado mojado autorado.
- SHA256 Runtime/runs.json: 7F5782256F1DD0B62CBB930023CBDB08FC82E817217F7207F90495F00BBD1448
- SHA256 Runtime/metrics.json: 714EDA435A06D908D459852C89755F4C42B4946ABCFE3D8817D3E3FEE90384FB
- SHA256 NightVision/summary.json: 37B16100BB8568FE7A9E7E55148B78C9BEBC804FF3673EAF25F73CF56C9EFDA9

## M10.01 - filtrado de huella de lluvia (laboratorio 11549d6)
Candidato PLUSD_RAIN_FOOTPRINT=1: fase de onda cos(32*x) tiene longitud
2*pi/32=.19635 unidades de celda. Control dejaba casi toda amplitud
incluso al alcanzar Nyquist (.09817 por pixel). Candidato conserva
100% hasta .055, 50% a .08, 5.08% a .09817 y cero desde .105.
Cuando no hay lluvia o la huella no resuelve ninguna onda, omite
el bucle de nueve celdas. Usa derivadas previas al control divergente;
anillos/salpicaduras se atenuan con su propia huella. No es un
integrador fisico exacto, no cambia recubrimiento autorado, porosidad
ni exposicion. Ruta optativa, flag fraccional 0.5 solo en material view
de escena 0, conservando los IDs diagnosticos y composicion normal.

83 backend + 180 app, formato, Clippy, Release candidato. RTX3060:
720p y 1080p, A/B/B2/A2, 72 cuadros cada toma (18 PNG por corrida),
144 capturas de lluvia, mas tres controles sin precipitacion
con material recubierto intacto. Validacion solicitada, sin VUID/error
observado. Metrica proxy temporal ROI de carretera, muestras cada 4
pixeles en 5 intervalos tras movimiento:
| Resolucion | A/A2 RGB8 MAE | B/B2 RGB8 MAE |
| --- | --- | --- |
| 720p | 1.24/1.25 | 1.16/1.09 |
| 1080p | .99/1.14 | 1.11/.93 |
A 720p se ve una reduccion indicativa; 1080p se solapa con el control.
No es separacion exclusiva de ondas ni prueba de ausencia de parpadeo.
Sin precipitacion, 97.200 muestras RGB8: A/B max1 y A/A2 max1,
MAE A/B .000504, control .000031.

La serie uncapped A/B/B/A 1080p estuvo contaminada por Blender que
arranco durante las mediciones; se detuvo la actividad GPU propia.
No atribuir sus FPS al filtro. El candidato permanece en el laboratorio,
sin fusionar a master ni prometer rendimiento. Repetir con GPU libre,
control del Release master exacto y candidato apagado/encendido
(3 modos), analizar coste de escena/planar, comprobar estructura y
solo integrar si la ruta apagada no regresa. El runtime oficial no cambia.

Harness en rama lab/loading-01, tools/validation/render/rain_footprint_qa.ps1.
Evidencia local No incluye/H1-RASTER-03/Runtime:
runs.json SHA256 D9B79FEADFB14751097011351DFE855026A96BCAD0FC0A8D09E27AAA90C5195C
metrics.json SHA256 81AE798B0C11351E5F2331E2BCF8B9CC95B4F75E3C4E078FB8C9E242E97686B6
wave-oracle.json SHA256 7DF0B4E0E79E156B647ECD1D509BEC8641349E9357EB827FAB9575311121EA9B
