# water · agua costera y reflejos

Esta categoría contiene los cálculos específicos del agua. El sombreado base
se ejecuta dentro del fragment shader de escena; `compose.frag` añade la
reflexión de espacio de pantalla y combina el resultado planar si está activo.
No hay un pipeline `water.vert`/`water.frag` independiente.

## Archivos y propietarios

| Archivo | Consumidor | Qué hace |
| --- | --- | --- |
| `costa.glsl` | `scene/terrain.frag` | Espectro de ondas en espacio de mundo, Fresnel, absorción por profundidad, cáusticas y espuma de orilla. |
| `reflejo-pantalla.glsl` | `scene/compose.frag` | Marcha de reflexión finita contra profundidad y color HDR de la escena. |

El pase planar dibuja una vista espejada de la escena opaca y entrega `planarColor`
a la composición. `present.rs` crea el target; los shaders de agua no crean ni
liberan imágenes Vulkan.

## Flujo de datos

1. `terrain.frag` reconoce `surface_type == 1` y llama a `shadeCoastalWater`.
2. El fragment shader escribe color transmisivo, normal perturbada, movimiento
   de ondulación y radiancia reflejada en `sceneLight`.
3. El agua guarda la huella subpíxel en `sceneMotion.z`; no usa ese buffer para
   historial temporal.
4. `compose.frag` usa la huella para suavizar SSR y planar a distancia; sustituye
   solo la radiancia reflejada, dejando cuerpo, transmisión y espuma del agua.
4. La composición aplica sombras de contacto, niebla, exposición y salida fílmica.

## Entradas compartidas

`costa.glsl` consume la cámara, el tiempo, nivel del mar y clima que `terrain.frag`
recibe por push constants, junto con `groundColor`, profundidad del lecho, normal
geométrica y dirección de luz. `reflejo-pantalla.glsl` comparte los bindings del
pase `scene/compose.frag`: color HDR, profundidad/normal, luz auxiliar y color
planar. Los contratos de descriptores están en `scene/README.md`.

## Filtrado y apariencia

- `waveSlope` usa derivadas de pantalla para atenuar frecuencias que el píxel ya
  no resuelve.
- Dos componentes de *cross chop* rompen la lectura de olas paralelas y usan el
  mismo filtro por derivadas.
- `sceneMotion.xy` conserva el offset de la normal para el UV planar; `.z` guarda
  la fracción de ola subpíxel solo en agua. La historia temporal no lee esa clase
  de superficie, de modo que los canales de desplazamiento de actores y follaje
  permanecen intactos.
- Cuando la huella de onda es subpíxel, `costa.glsl` amplía gradualmente la mezcla
  del reflejo con radiancia ambiente. Esto evita que una superficie lejana se
  convierta en una secuencia de franjas especulares.
- El oleaje se expresa como normales analíticas; la superficie no se desplaza en
  vértices. La espuma actual sigue la profundidad de orilla.

## Límites actuales

- SSR solo encuentra lo que está visible en el color y profundidad de pantalla.
- El planar refleja geometría opaca del encuadre espejado.
- No hay estela ligada a botes, spray, espuma de impacto ni partículas de lluvia
  sobre la superficie. Esos sistemas requieren emisores de escena con velocidad,
  vida, máscara de agua y composición temporal.
## Contrato de calidad visual cercana/lejana (LVC agua 0.1)

- La espuma no depende únicamente de poca profundidad: el gradiente del lecho
  en metros de mundo distingue una lámina plana de una costa inclinada.
- De cerca, conservar el espectro de normales y la espuma resuelta de la costa;
  de lejos, filtrar las componentes subpíxel de las ondas y la espuma según
  huella de píxel, sin discontinuidades por distancia o FOV.
- Mantener Fresnel, transmisión, refracción, SSR y reflejo planar; no se cambia
  el contrato de buffers/descriptores, ni se elimina geometría por distancia.
- Una playa perfectamente plana o un borde vertical necesita una máscara de
  orilla explícita; la heurística de gradiente no certifica esos casos.

Prueba física local 2026-12-31, RTX 3060, Vulkan nativo, 1280x720, 60 FPS
objetivo: control/candidato, campo LVC de 16 cadenas, 480 frames cada uno,
tres escenarios (lámina plana de 1,8 cm, pendiente del 2%, agua de 3,018 m).
Seis ejecuciones/2.880 frames presentados, sin errores de validación detectados;
18 capturas (tres por ejecución). En la lámina se eliminaron las manchas
blancas mientras se conservaron los reflejos de las torres. En la pendiente
se conserva la espuma cercana y se filtra al fondo. En agua profunda la
apariencia se conserva (diferencia media absoluta RGB cercana 0,035/255 en
frame 159). No se certifican todos los ángulos, materiales ni estabilidad larga.
El coste de escena observado plano 2,522 -> 2,617 ms; no es un benchmark
controlado de rendimiento ni una promesa de ahorro. Evidencia local aislada:
`No incluye/LVC/WaterNearFar-20261231-1252`.
## Reflejo planar LVC 0.2: detalle no es presencia

La huella subpíxel reduce la contribución puntual del SSR, pero no debe
borrar la silueta planar de un objeto lejano mezclándola con cielo. El plano
usa la muestra original cerca y un filtro cruzado de hasta cuatro muestras
adicionales (radio 0,75–2,25 texels) a distancia, mezclado continuamente.
La presencia planar pasa gradualmente de 1 a 0,85 en vez de 1 a 0,20; la
máscara de borde conserva el fallback de ambiente y el SSR sigue ponderado
por confianza. No cambia la ruta sin planar, los targets, ni sus bindings.

Examen local RTX 3060: 4 recorridos de 480 cuadros a 720p con giro / cambio
de LOD en campo de 16 cadenas: control/candidato planos y sin plano. 1.920
cuadros presentados, 12 capturas, sin error de validación detectado. En el
frame 159, diferencias RGB medias A/B cerca (y=600..719) 0,0045/255; en ROI
reflejo de torre lejana (x=705..814, y=382..419) 5,9926/255. Distancia RGB
media frente al fallback SSR candidato crece de 28,5667 a 34,4709 (20,67%);
indicador local de presencia, no prueba de fidelidad física ni de FPS.
Pase compose 1,3682 -> 1,4334 ms observado en ruta planar, sin banco aislado
de coste. SSR sin plano conserva su algoritmo; variación RGB media global
0,0228–0,0813 por captura bajo ejecución asíncrona; no implica identidad
bit a bit. Falta certificar salida de encuadre con actor dinámico, vidrio,
agua profunda y reflejo temporal combinado. Evidencia local:
`No incluye/LVC/ReflectionPresence-20261231-1307`.
## Director de reflejo LVC 0.3

La demanda de geometría se calcula desde la cámara principal y, si existe
el target planar activo sobre el agua, desde la cámara reflejada. Se toma
el mayor footprint y la menor profundidad de las proyecciones visibles,
excluyendo objetos enteramente bajo el plano. No se suman coberturas ni se
reserva una malla duplicada; permanece el presupuesto LVC y la retirada
por fence. La cadencia temporal de un clip es la más exigente de ambos
observadores y su predicción; utiliza una sola fase/pose autorada.

RTX 3060, 720p, 60 objetivo: torre autorada fuera de frustum directo pero
visible en agua (pitch 30°, focal 3). Control 252 triángulos; candidato
1.484 (High, `LVC_SWAP`); con planar desactivado permanece en 252 y el
reflejo desaparece. 3 ejecuciones finales de 240 cuadros (control anterior,
final planar/sin plano), validación sin errores detectados. Regresión
cadencia de clips: 640 cuadros, conserva 24/12/6 y vuelve a nativa en giro
rápido. 33 pruebas plusd-lvc y controles ash completos. Evidencia:
`No incluye/LVC/ReflectionDirector-20261231-1313`.

Es una demanda conservadora, no prueba de visibilidad de cada píxel de
agua; refleja geometría residente, no implementa reflejo de todo el mundo
ni certifica las poses y materiales de Rei en una misión real.
