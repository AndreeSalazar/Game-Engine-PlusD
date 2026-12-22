# Nieves: laboratorio de calidad visual de PlusD

Nieves es la escena de referencia del renderer Vulkan nativo. Cada carril se
cierra con un cambio que se puede ver, una toma de control y mediciones en el
mismo recorrido. Costa y el sandbox WGPU quedan como referencias separadas.
No se necesita Fab, contenido de terceros ni personajes para esta etapa.

## Reglas de construcción

- **Primero composición, luego detalle.** Camino, refugio y torre se leen
  desde el suelo. Un primer plano se pule antes de poblar el kilómetro siguiente.
- **Un mundo, varias capas.** La semilla y la página reproducen el relieve
  base. El clima añade estado superficial. Acciones, daño o excavación que
  cambian jugabilidad serían deltas de geometría con colisión propia. Un
  efecto de material no actualiza el suelo físico.
- **Procedural no significa arbitrario.** La semilla controla ráfagas y
  variación espacial; pendiente, abrigo, sendero y objetos dirigen dónde
  prende o desaparece la nieve. La autoría fija lo que el jugador debe leer.
- **CPU decide; GPU representa.** El reloj fijo está fuera del renderer.
  Vulkan recibe un estado pequeño; no se regeneran 169 páginas para una ráfaga.
  El terreno lejano debe poder inferir su aspecto sin simular cada metro.
- **No pagar por detalle invisible.** Vegetación y materiales usan presupuestos
  separados. Medir sombras, escena y composición; reservar complejidad para
  primeros planos y documentar el intercambio calidad/coste.

## Carriles de calidad

| Carril | Hoy | Siguiente salida visible y criterio |
| --- | --- | --- |
| 01 Dirección de arte y encuadre | Eje sendero–refugio–marco–torre, dos escenarios | Preparar cuatro tomas fijas: llegada, farol, ladera y torre. Mantener hitos legibles con sol y tormenta. |
| 02 Relieve y silueta | Páginas deterministas de 32 m, alturas y LOD | Drenajes y crestas con forma reconocible; comprobar uniones y normales sin saltos al cruzar una página. La erosión grande se cuece al generar, no a cada cuadro. |
| 03 Materiales y nieve | PBR nieve–roca, nieve pisada, contactos, huellas; prototipo de acumulación y deshielo | Separar nieve virgen, compactada, roca mojada e hielo sin añadir mapas enormes. Capturar seco, nevada y deshielo con idéntica cámara. |
| 04 Clima y atmósfera | Cielo/niebla invernal y primer frente con ráfagas sembradas | Separar clima regional de microclima; nieve visible, pérdida de visibilidad, claros y refugio verosímil. Copos 3D alrededor del jugador, con oclusión y abrigo simple; no se simula el choque físico de cada copo. |
| 05 Luz, exposición y sombras | Sombras direccionales, contactos y farol cálido | Exposición exterior/interior progresiva; comparar contraluz y suelo sin parpadeos. Medir primero las cascadas, que dominaron el GPU en el paseo base. |
| 06 Vegetación y detalle | Tres abetos ligeros para grupos; uno detallado cerca | LOD temporalmente estable, mejor silueta y cobertura de follaje, incluso en sombras. Sin multiplicar el ejemplar de 28 mil triángulos. |
| 07 Agua y hielo | Sin hidrología simulada en Nieves | Charcos visuales primero; sólo luego escorrentía y hielo que afecten al recorrido. Presupuestar vista cercana, reflejos y transición. |
| 08 Imagen en movimiento | Composición, historial y prueba a pie | Revisar brillos rasantes, perfiles de pinos, huellas y bordes de nieve: sin fantasmas ni ruido evidente en las cuatro tomas y durante el paseo. |
| 09 Arquitectura y audio | Refugio exterior, pasos y viento básicos | Una puerta y un interior; sonido amortiguado tras la pared. La luz y el viento de fuera se deben sentir diferentes sin HUD. |
| 10 Mundo jugable y persistencia | Cruce del marco y dos sectores | Refugio → batería → torre; calor o radio, retorno con consecuencia visible. Datos de misión separados del renderer y prueba guardar/cargar por cada rama. |
| 11 Streaming y coste | Dos sectores residentes reutilizables, benchmark de salto | Cargar por proximidad sin cortes al caminar. Priorizar páginas visibles, no replicar niebla/deltas innecesarios. Medir p95/p99, primer cuadro y memoria máxima. |
| 12 Herramientas y verificación | Scripts, perfiles y capturas del juego | Perfiles versionados por bioma, replay fijo, edición de parámetros y de la misión sin recompilar. Pruebas para mismas semillas, bordes y recuperación. |

## Referencias de estudio: cómo se tradujeron a Nieves

- [Ghost of Yōtei, desglose técnico de Sucker Punch](https://blog.playstation.com/2025/10/23/ghost-of-yotei-tech-deep-dive/):
  el viento conecta vegetación, partículas y atmósfera. En PlusD, el mismo
  eje y la misma ráfaga mueven la nevada, inclinan las copas y arrastran
  nieve superficial. El refugio corta la nevada dentro de su volumen
  y atenúa la densidad a sotavento, sin simular fluidos.
- [The Last of Us Part II, guía visual de Naughty Dog](https://blog.playstation.com/2020/10/27/naughty-dogs-guide-to-the-last-of-us-part-iis-photo-mode/):
  huellas, ramas y contrastes llevan la mirada al refugio. Aquí, el farol
  cálido conserva contraste frente al valle frío; el frente reduce la luz
  solar directa y la visibilidad lejana sin oscurecer artificialmente
  las luces locales.
- [Rise of the Tomb Raider, referencia técnica de deformación de nieve](https://media.gdcvault.com/gdc2017/Presentations/Longchamps_Nicolas_ShoreToHorizon_NOTES.pdf#page=30):
  referencia para un próximo tramo de nieve profunda que cambie de relieve.
  Las huellas de esta versión aún son apariencia de material; no hay
  desplazamiento de suelo ni cambio de colisión.

Los copos se generan **en una retícula 3D sembrada por celda**, con
tamaños distintos, caída y deriva. La cámara sólo elige el volumen a
dibujar y proyecta los copos. Se atenúan cerca de la vista y hasta los
20 m; la bruma resuelve las distancias mayores. Una pasada de Vulkan con
profundidad de escena oculta los copos tras objetos y los compone fuera
del historial temporal. No usa texturas externas ni reinicia al girar.
El volumen no es apto para todo Atlas sin la estrategia de orígenes por
página; la prueba actual es Nieves.

```powershell
pwsh -NoProfile -File .\tools\validation\nieves-snow\nieves-snow.ps1
```

La prueba congela la misma nevada y compara dos orientaciones desde el
mismo punto con controles sin partículas. En cielo compartido, los
píxeles de los copos deben seguir la reproyección 3D, no quedarse fijos
en el mismo píxel de pantalla. Para una comparación manual, usa
`--weather-at 22 --snow-off` como control del mismo frente.

Control del pase 3D en RTX 3060, 1600×900: **29 de 30 muestras de píxel**
siguieron la reproyección al girar 9° y **0** coincidieron fijas en
pantalla. El paseo completo con el frente en vivo cubrió los 14 puntos
en 1762 cuadros con **13,44 ms de p95**, **13,64 ms de p99** y **21,07 ms**
de máximo, con validación Vulkan. Evidencia en
`No incluye/Evidencia/Nieves-ash/2026-12-18/copos-3d/`.

## Qué significa que el terreno cambie «orgánicamente»

1. **Surface 0, implementado:** espesor medio de nieve fresca y humedad se
   integran a 10 Hz; el shader convierte el estado en cobertura local usando
   pendiente, ruido world-space y acumulación alrededor de props. La nieve
   nueva reduce el contraste de huellas; el deshielo oscurece y baja la
   rugosidad donde queda humedad. El relieve y la colisión no cambian.
2. **Surface 1, propuesta:** teselas dispersas para nieve, compactación y
   agua. Direcciones de viento y entradas/salidas en bordes compartidos
   determinan depósitos y surcos. Sólo se actualiza el anillo cercano;
   guardar teselas modificadas con versión, página y semilla. Al volver a
   una página descargada se integra el clima desde el último tick registrado.
3. **Geometry 1, propuesta:** sólo deformaciones que cambian el juego:
   ventisquero que tapa un atajo, surco profundo o derrumbe. Invalidar
   altura, malla/LOD y colisión para páginas sucias y sus vecinos. Hacer
   preparación fuera del hilo de presentación; publicar render y colisión
   con la misma revisión. Antes de publicar, validar que el jugador no
   quede debajo del nuevo suelo y que no aparezcan grietas ni escalones.
4. **Escala Atlas, propuesta:** coordenadas de página enteras y muestras
   locales, bordes canónicos y deltas acotados por región. El prototipo usa
   la ventana de Nieves; mover el origen o guardar efectos persistentes
   en Atlas necesita su propia validación, no una extrapolación del shader.

## Qué corre ahora

El [laboratorio de fractura](NIEVES-FRACTURA.md) prueba piezas, apoyos,
colisiones y salvado de estado al salir del sector durante la sesión.
Tiene pronósticos alternativos y un modo de carga GPU de copos.

- La secuencia de laboratorio de 64 s tiene cielo claro, nevada, deshielo y
  secado. Las tasas están aceleradas para ver el cambio; no son meteorología
  real. No hay nubes volumétricas, dinámica de fluidos, erosión geométrica,
  cambio de colisión, viento físico ni guardado de nieve.
- El frente de nieve está en `crates/plusd-game/src/winter.rs`; su reloj no
  depende de FPS ni se reinicia al cruzar el marco. La app nativa está en
  `src/vulkan/nieves/`, el relieve paginado en `crates/plusd-terrain/` y
  `src/atlas/`, y la apariencia en
  `GPU/VULKAN/plusd-vulkan/shaders/scene/`. El controlador de clima de
  Costa no se sustituye.
- El lanzador habitual conserva el aspecto y el benchmark de
  teletransporte de referencia. El clima se activa a propósito.

```powershell
.\tools\launchers\nieves\NievesVulkanClima.cmd
# F7 reinicia el frente; WASD camina; clic captura el ratón; E cruza.
pwsh -NoProfile -File .\tools\validation\nieves-snow\nieves-weather.ps1
```

El script guarda tres PNG y registros en `target/nieves-weather/<fecha>/`.
Valida los estados simulados, los cuadros del mismo encuadre y un paseo en
nevada. Para rendimiento, comparar resolución y tramo iguales, con y sin
frente; objetivo guía de 16,7 ms de p95 a 1600×900 en la RTX 3060, sin
convertir una muestra en promesa para todo el mapa.

### Primer control del frente, 2026-12-18

En la RTX 3060 a 1600×900, el mismo tramo de 362 cuadros dio **13,66 ms**
de p95 con cielo claro y **14,08 ms** con nevada al segundo 22. En el
recorrido completo (14 puntos, 1761 cuadros) con validación Vulkan y
frente en vivo, el p95 fue **14,22 ms**, el p99 **14,70 ms** y el máximo
**19,95 ms**. La nevada siguió avanzando tras el cruce a Torre. Las capturas
con validación activa distinguen 0 mm al inicio, 12,99 mm de capa media
simulada durante la nevada y 8,16 mm más humedad en el deshielo. Es espesor
del estado simulado, no desplazamiento geométrico ni una medida del suelo
real. Los PNG y los registros se conservan en
`No incluye/Evidencia/Nieves-ash/2026-12-18/laboratorio-clima/`.

Más detalles del renderer y la línea base: [NIEVES-VULKAN.md](NIEVES-VULKAN.md).
La hoja de ruta del motor sigue en [ROADMAP.md](ROADMAP.md).
