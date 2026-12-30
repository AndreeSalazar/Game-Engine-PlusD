# H5-RVS02 - prueba de compute Vulkan nativo

Autor de la idea LV/RVS: Eddi Andree Salazar Matos, 2026-12-30.
Estado: VERDE oraculo GPU aislado; AMARILLO integracion real y ahorro neto.

El backend ejecuta el SPIR-V con Ash, en un carril sin ventana. Cuatro
buffers: color de ancla, salida RGB+mascara, profundidad/normal y tags
de identidad/proteccion. Alpha 0 significa MUST_RENDER_NATIVE, no pixel
negro para mostrar. Conserva la geometria y prioridad nativas; no
modifica el raster ni usa RT Cores/Tensor Cores.

Examen (SDK 1.4.350, RTX 3060 Vulkan 1.4.341):
- 129x73: 7686 aceptados, 1731 nativos.
- 128x72: 7273 aceptados, 1943 nativos (NaN, infinito, negativa, identidad
  ausente, normal incompatible, ultimo borde sin ancla).
- 17x11: 85 aceptados, 102 nativos (cambio de profundidad/normal).
- Epoch obsoleta: 9417 de 9417 revocados.
- 1920x1080: 518400 anclas (25%), 1820224 aceptados (87.78%),
  253376 requieren raster nativo; error absoluto maximo 0 respecto
  al oraculo CPU sintetico. Dos dispatch: 0.347840 y 0.351968 ms.
- 259 pruebas Rust (170 app, 75 backend, 14 RVS), una ignorada previa.
  Clippy app -D warnings. Capa Khronos y validacion de sincronizacion
  activadas; sin mensajes de validacion observados.

Los 107827200 bytes (~103 MiB) de buffers logicos del banco
no son una reduccion demostrada de VRAM. Las medidas son solo del dispatch,
no incluyen guias, cargas, readback ni fallback. No implican FPS final.
El shader compara patrones sinteticos, no garantiza fidelidad de materiales
arbitrarios; falta examen con texturas, luces y movimiento de escena.

Ejecutar con:
```powershell
$env:PLUSD_VK_VALIDATION=1
$env:VK_LAYER_VALIDATE_SYNC=1
cargo run --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan -- --rvs-gpu-exam
```

Siguiente: generar guias y anclas reales de la escena; ejecutar color
nativo solo en rechazados y comparar coste total con A/A B/B A/B. No
activar globalmente ni combinar VRS con RVS sin su propio examen.
Master y juego oficial no se modificaron. Sin push.
