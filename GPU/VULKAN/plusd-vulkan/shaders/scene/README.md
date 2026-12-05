# scene · costa, actor y cielo

`terrain.vert` y `terrain.frag` dibujan el valle, el muelle, la vegetación, el
actor y el cielo. El fragment shader también incorpora las funciones de agua
costera. La geometría va a un target HDR y luego pasa por composición, efectos
temporales y tone mapping.

## Layout que usa el shader

| Set 0 binding | Recurso | Etapa |
| ---: | --- | --- |
| 0 | Paleta/vertices ASH | vertex |
| 1 | Color de suelo | fragment |
| 2 | Datos de superficie del suelo | fragment |
| 3 | Color del muelle | fragment |
| 4 | Datos de superficie del muelle | fragment |
| 5 | `SceneProbeData`, uniforme std140 de 1600 B | vertex + fragment |

La cámara, el reloj, el sol, el color del cielo y la exposición son push
constants. No existe aquí un set genérico de cámara y luces como el que
figuraba en documentación anterior.

## Luz de escena

`SceneProbeData` contiene la pose anterior, hasta 16 sondas de irradiancia, 16
cajas que limitan su visibilidad y hasta 8 luces puntuales. Una luz usa
`[posición XYZ, radio en metros]` y `[RGB lineal, lúmenes]`; el shader aplica
caída cuadrática con distancia inversa al cuadrado y un límite suave por radio.
La escena Costa carga las luces desde
`projects/Costa PlusD/Assets/Paseo.scene.lights.json`; las rutas laterales se
limitan al directorio del sector.

Las luces actuales iluminan personaje, terreno, tablones, palmeras, hierba y
agua. Su aporte entra en el canal indirecto para que el pase de oclusión de
pantalla no lo confunda con el sol. Aún no tienen mapas de sombra propios ni
mallas de faroles emisivos. El ciclo `Ciclo-luz.json` aplica compensación EV
estática por hora; no es adaptación automática por histograma de luminancia.

## Materiales y pases

- Suelo combina variación de tierra, césped y roca con normales derivadas,
rugosidad, humedad y oclusión de cavidad.
- Muelle usa mapas de color y superficie con normal, oclusión y rugosidad.
- Vegetación añade respuesta de doble cara. El adaptador del actor conecta tela,
piel, córnea y cintas de cabello a la biblioteca reutilizable de
`materials/personaje_*.glsl`; sus límites y parámetros están en
`materials/README.md`. Las cintas actuales no simulan hebras ni guías.
- Agua combina absorción, refracción, oleaje filtrado por tamaño de píxel,
caústicas, reflexión planar/SSR y brillos puntuales de las luces locales.
- `compose.frag` resuelve oclusión, reflejos, rebote aproximado, exposición y
curva fílmica. Su SSAO usa dos radios y 16 direcciones por radio con giro estable por píxel, sin ruido temporal; la normalización conserva la intensidad media anterior.

La ruta raster no implementa todavía GI física completa, sombras locales para
cada lámpara, adaptación de exposición por histograma, niebla volumétrica ni
simulación de fibras del cabello. Cada sistema debe tener su propio pase,
presupuesto y evidencia antes de activarse en la escena completa.
