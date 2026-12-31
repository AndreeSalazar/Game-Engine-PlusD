# LVC V6.2 - cadencia visual regional (Temporal LOD)
31/12/2026. Autor Eddi Andreé Salazar Matos.

## Leyes del Director
- Separar resolución geométrica, frecuencia de actualización visual y
  reloj del mundo. La cámara, input, física, gameplay, animación principal,
  UI y la presentación de pantalla no se ralentizan.
- Solo clips ambientales independientes con contrato optativo
  ambient.temporal: bounds3 y max_step_m. El Loader verifica cada vértice
  dentro de la envolvente y la distancia entre esquinas indexadas
  correspondientes de todas las muestras adyacentes; también el wrap si
  el clip no es ping-pong. Normales, RGB y UV/materiales deben coincidir.
  Un contrato mal formado se rechaza; sin contrato se conserva el clip
  nativo. La geometría y los clips originales no se modifican.
- PLUSD_TEMPORAL_LOD=1 habilita el piloto. Frecuencia nativa dentro de
  20 m o para cobertura proyectada de 8.000 px o mayor. Medio para
  detalles pequeños; cuarto solo por debajo de 2.000 px. Nunca superar
  la cota estimada de 0,75 px de movimiento por las muestras omitidas.
  Usar profundidad mínima, sensibilidad fuera del eje y el viewport
  actual; el cálculo no es prueba de visibilidad o de error de sombreado.
- Reutilizar la ventana de índices residente, no copiar ni re-subir malla.
  La selección usa la fase del reloj original cada vez: stride 1/2/4,
  por ejemplo 24/12/6 muestras por segundo, no FPS de la pantalla.
  No acumular retraso ni perder eventos de gameplay (no son admitidos).
- Linterna Vectorial usa su previsión de posición a dos segundos, que
  puede subir la cadencia antes de que llegue el jugador; no bajarla.
  Giro >35 grados/s, traslación >8 m/s, cambio de zoom/viewport,
  discontinuidad o previsión >16 m fuerzan nativo; sin vista válida
  también nativo. Reacción a la última vista disponible (un cuadro
  de observación), no promesa de predicción perfecta. Si está fuera de
  pantalla, conservar nativo porque no hay prueba de sombra/oclusión.
- La malla se sigue dibujando en todos los cuadros, con profundidad y
  cámara actuales. Esta V6.2 no reduce directamente frecuencia de
  raster ni de evaluación de píxeles. Reutilización GPU temporal por
  región con comprobación de profundidad/normal/material/disoclusión,
  interpolación y sombreado, y segmentación certificada de un Titán real
  quedan para etapas siguientes. No aplicar a VFX sensibles, transparencia,
  personajes ni objetos interactivos sin un contrato especializado.

## Prueba física
tools/validation/lvc_temporal.py ROOT EXE OUTPUT. Tres paneles originales
animados a 24 muestras/s, 120 poses cada uno, movimiento verificado
<=0,0031 m por muestra. RTX 3060, Vulkan, raster Standard, 1280x720,
cap60, 320 cuadros por perfil. Fases de 80 cuadros: cámara estable,
giro alterno rápido, estable, acercamiento. 640 cuadros del banco final,
sin errores de validación detectados.

| Fase | Nativo (cerca/medio/fondo) | Adaptativo |
|---|---|---|
| Estable 1 | 33/33/33 | 33/17/9 |
| Giro rápido | 33/33/33 | 33/33/33 |
| Estable 2 | 33/33/33 | 33/17/10 |
| Acercamiento | 32/32/32 | 32/32/32 |

En la primera fase el medio cambió ventana 48,5% menos veces y el fondo
72,7% menos veces; al giro regresaron a nativo y el acercamiento no
redujo muestras. Total 393 -> 314 cambios de índice de animación
(20,1% menos en este banco, no ahorro de VRAM, GPU ni aumento de FPS).
Pruebas unitarias: previsión anticipa acercamiento, zoom, giro vertical,
región grande lejana, reloj sin acumulación, contrato de movimiento y
atributos negativos. 360 pruebas pasadas, una ignorada, Clippy sin
warnings. Evidencia local No incluye/LVC/TemporalV62Final.
