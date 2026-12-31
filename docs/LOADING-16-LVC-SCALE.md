# LVC V6 - escala extrema y cámara humana
31/12/2026. Autor Eddi Andreé Salazar Matos.

## Reglas
- Escala y profundidad son contratos distintos. Mantener geometría local
  estándar en RGBA16F; activar PLUSD_LONG_RANGE_GEOMETRY=1 únicamente
  cuando el alcance supere el máximo finito representable (65.504 m).
- Verificar el soporte Vulkan del formato RGBA32F antes de crear la ruta.
  Solo cambia el G-buffer geométrico actual e histórico; no subir todo
  HDR a 32 bits. Coste teórico adicional: 14,06 MiB a 720p y 31,64 MiB
  a 1080p; no equivale a consumo total de VRAM.
- Ruta experimental raster; perfiles CINE/RVS no certificados en esta
  combinación. Mantener por defecto el camino local de siempre.
- Coordenada CPU f64 con origen por celda y posición relativa f32:
  prueba de centímetros a 4.000 km. La integración del origen global,
  física, navegación y profundidad invertida siguen pendientes.
- No borrar siluetas por distancia; mantener base, error proyectado,
  presupuesto y retiros por fence. No confundir escala de geometría,
  distancia de cámara y visibilidad atmosférica.

## Evidencia reproducible
tools/validation/lvc_kilo.py escala un Sentinel original del taller
Blender a 180.000 m. RTX 3060, Vulkan físico, 1280x720, raster,
320 cuadros por ejecución, cuatro posiciones de cámara. En RGBA16F
las muestras de profundidad positivas saturaron en 65.504 m; en
RGBA32F los máximos por región 32x32 fueron 4.000.055,30 / 601.576,25 /
107.689,33 / 4.000.055,30 m. No son distancias de centro exactas.
Swaps Medium, High, Low y tres retiros por fence en cada ejecución.
Control normal con fade y control local concluidos sin errores de
validación detectados. No implica una mejora de FPS.

## Modelo real desde el suelo
QA privada de solo lectura, no se versionan modelos del juego.
Copia geométrica estática del modelo aprobado: 31,23 m de altura
evaluada -> 180.000 m; 80.372 triángulos y 146.955 vértices. Modelo
humano real usado como referencia (altura de bounds 1,88 m).
La fuente original permaneció con el mismo SHA256. Sin modificar
modelo, animaciones, misión ni ejecutable oficial.
320 cuadros, cámara a 1,70 m, cerca 0,5 m y lejos 700 km.
Posiciones z=125/240 km y ángulos 22/65/30 grados; máximos de
profundidad 188.139,86 / 139.976,06 / 228.372,19 / 228.372,19 m.
La vista normal presenta fuerte niebla atmosférica; la vista de
materiales sin niebla muestra el modelo íntegro. Ajuste atmosférico
artístico pendiente. Esta prueba estática no certifica LOD del modelo
privado ni física o animación a 180 km.

Evidencia local en No incluye/LVC: KiloDepth, KiloNormal, KiloFinal,
KiloLocalControl y VigiaGround (export.py, fixture.py, run.log, PNGs).
345 pruebas pasadas, 1 ignorada; Clippy sin warnings.
