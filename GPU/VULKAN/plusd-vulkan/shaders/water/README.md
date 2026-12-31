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
