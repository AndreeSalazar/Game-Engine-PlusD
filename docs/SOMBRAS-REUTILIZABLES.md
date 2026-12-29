# Reutilización de profundidad direccional — v0.1

Dos opciones diagnósticas independientes. Sin ellas, la ruta de sombra anterior
continúa intacta. No se reduce resolución, número de cascadas ni detalle de
geometría.

- PLUSD_SHADOW_CACHE: conserva la imagen de profundidad final cuando las tres
  matrices de luz, pose, luz y firmas de todos los casters coinciden exactamente.
  Una nueva malla recibe identidad nueva; cambiar ventana de índices/visibilidad
  altera firma. Deformación desconocida, reloj de pose negativo, invierno,
  fracture, eyes y spotlight local conservan render tradicional.
- PLUSD_SHADOW_STATIC_SPLIT: tres mapas estáticos transferibles separados,
  aproximadamente 36 MiB extras a las resoluciones actuales. Dibuja casters
  estáticos en mapa independiente, copia su profundidad al mapa final y
  superpone casters móviles con LOAD y depth test LESS. El resultado exacto
  fusiona ambas capas antes de que composición lo lea. Se invalida por
  proyección, luz, identidad/ventana/visibilidad del caster estático; resize
  crea mapas nuevos. La admisión exige mayoría estática (al menos 12000
  triángulos, al menos el doble de índices dinámicos) y dos proyecciones
  consecutivas iguales. Esta es una heurística conservadora, no un predictor
  general de rendimiento. No cambiar calidad ni ocultar objetos.
- El contador informa redraw/hits por frame para caché de imagen exacta y por
  cascada para profundidad estática. Las dos opciones permanecen opt-in hasta
  validar más hardware, escenas y perfiles. No congelan animaciones.

## Evidencia en RTX 3060, 29 dec 2026

121 cuadros, debug, 1280x720, entrada fija, validación. No incluye/Aurora-06/
Shadow-Reuse-01 y Shadow-Split-01 contienen registros y capturas.
- Aurora fija: 13,74 a 31,18 FPS de pared; segunda media de 60 sombras
  35,65 a 0,01 ms; 119 aciertos / 120 cuadros. Firma PNG direccional idéntica.
- Vida animada: caché exacta sola 0 aciertos; mapa de sombras idéntico.
- División estática inicial: Vida 15,79 a 27,63 FPS de pared, segundo bloque
  29,64 a 8,09 ms; 357/360 cascadas estáticas reutilizadas. PNG idéntico.
- Tras admisión, Vida y Paseo producen hashes idénticos al control. Paseo
  con cámara dinámica rechaza división: base móvil predominante, sin mejora.
- Render completo Vida (sin diagnóstico/captura): 16,05 a 28,62 FPS de pared;
  segundos bloques GPU sombras 30,98 a 8,35, escena 9,57 a 9,67, composición
  2,33 a 2,16 ms. El tiempo de pared incluye primera carga.
- 209 pruebas ash, Clippy y estructura. Validación Vulkan sin avisos en
  las ejecuciones de prueba. No es una certificación de 60 FPS ni de otras
  GPU o de juego completo. La ventana de resize bajo opt-in se valida
  después. La imagen de terreno no necesita recálculo de sombras estáticas
  por cada pose en escenas con cámara de luz estable.