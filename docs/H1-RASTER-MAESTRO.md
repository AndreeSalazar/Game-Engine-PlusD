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
| M11 | SSR identidad/validez | Cara vertical del atlas no receptora debe poder ser fuente valida; rechazar autorreflejo y superficies no admitidas | Verde local diagnóstico |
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
