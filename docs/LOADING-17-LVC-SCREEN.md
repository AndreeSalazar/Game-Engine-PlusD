# LVC V6.1 - Director por cobertura y anticipación
31/12/2026. Autor Eddi Andreé Salazar Matos.

## Contratos
- La distancia no determina por sí sola la importancia. El tamaño aparente,
  la orientación, el error geométrico certificado y el presupuesto deciden.
- Proyectar los ocho vértices de la AABB en f64; recortar sus doce aristas
  contra el plano positivo de 1 cm antes de dividir por profundidad.
  Limitar el rectángulo resultante al viewport real. La estimación es
  conservadora: no es oclusión, visibilidad de triángulos ni conteo GPU
  de fragmentos. Mantener la profundidad más próxima como cota del error.
- Un objeto completamente detrás/fuera no recibe ganancia visible. Para
  geometría dentro del guard de 1 cm, conservar alta calidad si el test
  conservador de los planos laterales todavía admite visibilidad.
- Ganancia: reducción de error proyectado por raíz de cobertura visible.
  Usar el mayor entre ganancia actual y 50% de la prevista. El pronóstico
  no cambia la clase de admisión: objeto visible precede a especulativo.
- Mantener histéresis, 350 ms de democión opcional, presupuesto común,
  base residente, fading y retiros exclusivamente después de fences.
  La presión de memoria puede reducir detalle; no omitir la base.
- No modificar modelos, materiales, física o reglas del juego.
  Reconstrucción por partes e impostores con límites de silueta, medición
  de oclusión, niebla artística y cambio de origen GPU son futuros.

## Pruebas
Siete nuevas pruebas Rust, incluidos recorte lateral (36.000 px vs área
sin recortar de 129.600 px), AABB que atraviesa cámara, guard próximo,
coloso lejano frente a objeto pequeño, giro con escala extrema y
prioridad predicha sin saltar clase.

Banco RTX 3060: 16 cadenas originales Blender, 480 cuadros por cap.
| Cap | Pico payload | Swaps |
|---:|---:|---:|
| 8.388.608 B | 1.665.024 B | 26 |
| 823.296 B | 820.944 B | 19 |

45 swaps/45 retiros verificados y 16 bases mantenidas, sin errores de
validación detectados. Estos resultados coinciden con V5.2; no se afirma
ahorro medido de FPS ni de VRAM física por el nuevo algoritmo.

## Giro a escala extrema
tools/validation/lvc_kilo.py ... --eye. Sentinel original del taller
escalado a 180.000 m (no el modelo privado del juego). Raster albedo
diagnóstico, RGBA32F optativo, 1280x720, 320 cuadros, eye y=1,70 m,
near=0,5 m, far=6.000 km. Se mantiene z=120 km en los últimos dos
checkpoints; una rotación de 180° cambia la representación sin distancia.

| Frame | z | Triángulos residentes | Profundidad máxima región |
|---:|---:|---:|---:|
| 79 | 4.000 km | 372 low | 4.023.529 m |
| 159 | 600 km | 756 medium | 628.624,2 m |
| 239 | 120 km | 2.484 high | 154.951,42 m |
| 319 | 120 km (giro) | 372 low | 0 (sin cobertura) |

85,0% menos triángulos residentes tras el giro, base retenida y
3 retiros verificados. No equivale a la reducción de GPU/VRAM total.
Control V6 normal completó también 320 cuadros y 3 swaps.
Evidencia local: No incluye/LVC/DirectorV61Eye, DirectorV61Final,
DirectorV61Kilo. La captura privada previa V6 no es esta cadena LOD.

352 pruebas pasadas entre LVC/Loader/app/backend, una ignorada; Clippy sin warnings.
