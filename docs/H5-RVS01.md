# H5-RVS01 - Reconstruccion Visual Selectiva (RVS) 0.1.0

Autor de la idea LV/RVS: Eddi Andree Salazar Matos, 2026-12-30.
Estado: VERDE contrato/oraculo CPU; AMARILLO integracion GPU, calidad en
escena, rendimiento y madurez global. No es DLSS/FSR ni un clon de ellos.
Referencia publica: [AMD FSR temporal](https://gpuopen.com/manuals/fsr_sdk/techniques/super-resolution-upscaler/).
SUPER GRAFO b2cb8a7: jerarquia y admision conservadora LV-RVS 0.1.

## Carril y responsabilidades
- Dueño: crates/plusd-rvs, sin dependencias, no_std y unsafe prohibido.
- Come: prioridad, distancia, error proyectado, certificados LOD/VRS/RVS,
  identidad de guias; capa de color opaca reducida (anclas de 2x2) y guias
  a resolucion nativa: identidad receptor/material, profundidad lineal,
  normal unitaria y proteccion artistica.
- Entrega: decision nativa/media/lejana, reconstruccion bilineal guiada
  o None = MUST_RENDER_NATIVE. Una ausencia nunca es color negro.
- Consumidor concreto: ejecutable raiz plusd-vulkan --rvs-exam.
  El backend conserva (en siguiente hito) el ownership de imagenes,
  buffers, barreras y commands; no depende directamente del crate.
  El ejecutable conecta crates. Raster sigue predeterminado.
- LV omite color directo invisible por prueba propia; no elimina sombras,
  reflejos, GI o colisiones. RVS solo aplica en color opaco desacoplado.
- La distancia propone, el error proyectado y la prioridad deciden.
  Histeresis solo al reducir calidad; restaurar calidad inmediatamente
  ante giro, movimiento/disocclusion, epoch invalida o incertidumbre.
  No mezclar muestras de otro material, profundidad o normal;
  no apilar 2x2 VRS y RVS sin examen combinado. Cerca y Titan/contornos
  relevantes, Rei, UI, vidrio, humo y guias nativos.

## Prueba de salida
```powershell
cargo test --locked --offline -p plusd-rvs
cargo run --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan -- --rvs-exam
```
14 pruebas propias; 74 backend (1 microbenchmark ignorado), 170 app,
258 aprobadas en total. fmt, StructureOnly y Clippy app sin advertencias.
Oraculo 129x73 impar, 9417 pixeles, 2405 muestras de color (25.54%),
7686 reconstrucciones (81.62%), 1731 nativos requeridos (18.38%),
error absoluto maximo 0 en gradientes sinteticos, 9417/9417 revocados
por epoch anterior. Las guias siguen a resolucion nativa y el fallback
requiere trabajo real; no equivale a ahorro de FPS ni de VRAM.
Todavia no se ejecuta RVS en GPU ni se cambia el pipeline de juego.

## Madurez siguiente
1. Compute Vulkan con buffers acotados, compara resultado y mascara de
   native-required contra oraculo CPU; probar casos impares y cambio de epoch.
2. Consumir guias reales del render y color opaco separado; dibujar fallback
   nativo en regiones rechazadas (no render duplicado de toda escena).
   Evaluar coste de las guias y composicion.
3. Integrar LV con error proyectado, transiciones LOD y cobertura. Comparar
   referencia nativa A/A B/B A/B, movimiento, desoclusiones, humo/agua.
4. Historia reproyectada solo con motion y mascaras verificadas. Opcional
   algoritmos ML posteriores; no requerir Tensor Cores ni un proveedor.
5. Perf UNCAPPED, p95/p99, VRAM, C06-S/C07-L, GT1030 y AMD fisicas.
