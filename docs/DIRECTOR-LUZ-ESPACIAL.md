# Director de luz espacial 0.1 (laboratorio Vulkan / 31 diciembre 2026)

## Referencias públicas y objetivo
- [Clustered Deferred and Forward Shading, Olsson et al. 2012](https://diglib.eg.org/items/6342d4d6-5220-4376-a5c6-a153058f4a3c):
  agrupar receptores espaciales y limitar listas de luces por región.
- [ReSTIR DI, Bitterli et al. 2020](https://research.nvidia.com/publication/2020-07_spatiotemporal-reservoir-resampling-real-time-ray-tracing-dynamic-direct):
  selección y reutilización de muestras de luces con vecinos e historia.
- [Rearchitecting Spatiotemporal Resampling for Production](https://research.nvidia.com/labs/rtr/publication/wyman2021rearchitecting/):
  coherencia, coste, estabilidad y parámetros de calidad.
- [FidelityFX Hybrid Shadows](https://gpuopen.com/fidelityfx-hybrid-shadows/):
  sombreado raster y rayos en regiones específicas; referencia técnica,
  no dependencia DXR del motor.
- [Dynamic lighting in God of War 3, SIGGRAPH 2011](https://www.advances.realtimerendering.com/s2011/index.html):
  agregación de contribuciones y coherencia de iluminación.

## Contrato del piloto
PLUSD_LIGHT_VIEW=1 habilita el selector de pool adaptive v1 (hasta 256
luces importadas, 8 slots residentes). No es clustered shading por píxel
ni ReSTIR completo. La cámara aporta región cercana, centro, lados, altura
y dos distancias de proyección (12/26 m), máximo 20 muestras, ponderación
de relevancia y hasta 2 plazas reservadas para contribución cercana. Se
evalúa distancia/radio, intensidad, color y emisor orientado según el
score existente. Usa hasta seis muestras del observador reflejado cuando
existe plano activo y están sobre agua. La clasificación es una
heurística de demanda, no prueba de oclusión real. Conserva índice estable,
histeresis, invalidación de historia al cambiar conjunto y límite 8; FOV,
roll, aspect ratio y cambios de plano también invalidan el hint. Si el
hint no es válido vuelve al selector anterior.

## Evidencia real
RTX 3060, 1280x720, 120 cuadros por ejecución, 5 ejecuciones (600 cuadros)
sin VUID/error observado. 16 luces: selector previo ids 0,1; nuevo
0,1,2,3. Dos luces laterales recuperadas, 38.848 píxeles cambiaron
respecto al selector previo. Referencia legacy de cuatro luces:
921.552 de 921.600 píxeles exactos, todos dentro de 1 RGB8.
Pool 256: mismo resultado de selección 4/256, 921.548/921.600 exactos,
todos dentro de una unidad. Rechaza 252 luces irrelevantes, no prueba
que pueda dibujar 256 luces simultáneas. No medir FPS como ahorro:
la nueva ruta restaura luces que antes faltaban.
5 pruebas local_lights (incluyendo dos nuevas: zoom y observador
reflejado), 357 controles ash, 1 ignorada, fmt/Clippy/Release.
Evidencia No incluye/LVC/LightDirector-20261231-1348.

Reproducir con python tools/validation/light_director_fixture.py OUT;
abrir OUT/adaptive, OUT/stress256 y OUT/reference, flags
PLUSD_LIGHT_VIEW=0/1, PLUSD_VK_FRAMES=120 y PLUSD_VK_VALIDATION=1,
PLUSD_VK_SIN_REFLEJO_PLANAR=1 para aislamiento de cámara directa.

## Puertas siguientes
1. ROI espacio mundo/volumen con clasificación conservadora, índices por
   región y clusters GPU; elevar límite de verdaderas luces activas sólo
   después de medir presupuesto de buffers, evaluación, sombras y FPS.
2. Prioridad por contribución luminosa, introducción/retirada gradual
   de luces, conservar luces narrativas y reflejos, cero parpadeo.
3. Luces de área y sombras dinámicas: clasificar tiles sólo si necesitan
   precisión; ruta raster para lit/occluded resuelto, rayos en bordes.
4. Reutilizar muestras verificadas (evidencia actual, reproyección,
   desoclusión, movimiento) antes de estudiar ReSTIR completo.
5. Integrar RT→SSR sin pérdida al desvanecer; no reutilizar historial
   inválido. Este carril requiere coordinación con composición ASTRA.
6. Sombra macro de titanes (estudio 4096 m separado), vidrio+humo,
   misión real, pruebas hardware y resistencia larga al final.
