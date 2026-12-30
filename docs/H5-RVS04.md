# H5-RVS04 - guias del recinto CINE y difuso directo

Autor de la idea LV/RVS: Eddi Andree Salazar Matos, 2026-12-30.
VERDE local: identidad de cara en fixture auditado y reconstruccion exacta
del difuso directo cuantizado. AMARILLO produccion, luces variables, ahorro.

- Room-PBR.ashmesh: 56 vertices, 14 quads disjuntos, 28 triangulos.
  Cada par comparte su primer indice y una normal/material constante.
  ID real de cara = indice de vertice provocador +1, no hash de color.
  Seis caras visibles [1,5,9,33,41,49]; 640860 receptores.
  Esto no certifica GLB arbitrario ni mallas con indices compartidos.
- Modos 36..39: difuso directo (sin especular/RT), cara, normal y profundidad.
  Capturas reales Vulkan 1280x720, camara fija, 4 frames por captura.
  Empaquetado 18 bits de ID/profundidad en niveles RGB de PNG sRGB;
  normal cuantizada renormalizada; radiancia x256 con mapeo racional.
  No es G-buffer nativo de precision completa. A/A direct y face exactas.
- 160160 anclas de receptores; 473477 no-anclas reconstruidas,
  7223 no-anclas necesariamente nativas. GPU/CPU exactos.
  Error cero vs referencia RGB cuantizada en cada aceptado.
  El difuso es constante por cara en este banco (237751 pixeles no negros);
  no generalizar a sombras complejas/texturas/luz animada.
- Dos despachos 0.144896/0.144576 ms. No incluye costo de guias, anclas,
  readback, fallback o composicion; no es ganancia de FPS.
- Raster sin diagnostico: master/candidato 921600 pixeles RGB identicos.
  Validacion Vulkan/sincronizacion sin mensajes observados.
- Backend 75, app 172, RVS 15 (del hito anterior): 262 pruebas.
  Clippy app -D warnings. Release compilado; debug agotaba pila al abrir
  esta escena, prueba debug no aprobada. Master Release restaurado
  y hash de runtime VOID WORLD intacto.

## Proxima puerta
Identidad de receptor explicita y persistente en las mallas, superficie
directa con textura/luz variable y mascara nativa de restauracion.
Medir shading omitido real, coste de la cadena y estabilidad temporal.
No confundir contar reconstrucciones con reducir shading.

Reproducir en laboratorio: tools/validation/rvs_face_capture.py recibe raiz
del laboratorio y ejecutable Release candidato. Produce carpeta de evidencia
nueva, no sobreescribe registros anteriores. Se requiere PIL local.
