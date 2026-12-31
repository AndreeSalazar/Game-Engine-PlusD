# LVC V6.3 - cadencia GPU global de sombras por cascada
31/12/2026. Autor Eddi Andreé Salazar Matos.

## Leyes
- La pantalla completa, geometría, cámara, entrada y composición siguen
  actualizándose cada cuadro. No se congela una captura anterior.
- PLUSD_SHADOW_CACHE=1 + PLUSD_SHADOW_CASCADE_CACHE=1: cada mapa de
  profundidad direccional se conserva independientemente si su matriz
  de luz coincide bit a bit. Actor, pose, luz, identidades y ventanas de
  índices de TODOS los casters también deben coincidir. Cambio de estos
  datos, falta de firma, caster temporal, foco local u otra exclusión
  existente invalidan todos. No se fija el reloj del juego.
- No crear copias ni recursos GPU nuevos para este candidato. Importar
  únicamente las imágenes previamente terminadas y que tienen firma
  válida; el carril Vulkan y sus barreras siguen iguales.
- La cascada cercana puede cambiar y renderizar mientras media/lejana
  se mantienen. El snap a texel existente hace más persistente la
  proyección lejana. Si un giro, desplazamiento o cambio de iluminación
  modifica su matriz, también se vuelve a calcular esa cascada.
  No imponer una demora fija ni reutilizar sombras aproximadas.
- Si todas las cascadas se reutilizan, el plan conserva el comportamiento
  anterior. La ruta de radiancia temporal solo recibe certificado cuando
  TODAS se reutilizan; no se amplía artificialmente su permiso.
- No repetir el cache de píxeles de GI de GI-TEMPORAL-CERT-01, que tuvo
  coste total mayor. El próximo carril de iluminación secundaria debe
  ser persistente en coordenadas del mundo, con dependencias verificables
  y fallback; regiones dinámicas, agua, vidrio, humo y oclusión requieren
  pruebas separadas. No considerar resuelto el sombreado temporal global
  ni el rendimiento general del juego. Optativo hasta certificar escenas
  representativas con actores y luces móviles.

## Banco físico
tools/validation/lvc_shadow_cadence.py ROOT EXE OUTPUT. Escena original
sintética con 28 bloques y terreno; sin actor animado. El reloj de actor
se fija en cero SOLAMENTE en este QA. RTX 3060, Vulkan físico,
1280x720, cap60; cinco ejecuciones de 320 cuadros (1.600).
Dos diagnósticos de visibilidad, render normal A/B y control A/A.
Sin errores de validación detectados.

| Fase, 80 cuadros | Control: hits cerca/medio/lejos | Regional |
|---|---|---|
| Quieto | 79/79/79 | 79/79/79 |
| Desplazamiento lento | 9/9/9 | 22/29/51 |
| Movimiento rápido | 0/0/0 | 0/11/38 |
| Quieto después de mover | 79/79/79 | 79/79/79 |

Caché anterior 501 mapas reutilizados, candidato 625 de 960; 124
redraws evitados de 459 (27,0%), 93 cuadros con hits parciales.
No equivale a 27% menos tiempo GPU. Las cuatro imágenes de visibilidad
de sombras fueron 100% idénticas; el render normal tuvo 99,94–99,99%
píxeles exactos y máximo 1 código RGB8 de diferencia. Control A/A:
99,82–99,96%, también máximo 1. No se afirma identidad de toda escena
ni ausencia de regresiones en contenidos no examinados.

Timestamps Sun de cinco bloques de 60 cuadros en modo normal:
A 0,07442 ms de media, B 0,05724 ms, A repetido 0,07268 ms.
El diagnóstico de sombra no mostró mejora de media. Costes pequeños
y variables; no certifica FPS ni un ahorro global de GPU.

361 pruebas superadas, una ignorada; Clippy limpio.
Evidencia local No incluye/LVC/ShadowV63Final (result.json, logs y PNG).
