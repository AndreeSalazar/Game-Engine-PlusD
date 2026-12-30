# CPU kernels — plan modular N01–N12

El crate plusd-cpu-kernels es hoja independiente sin Vulkan ni dependencias externas. API segura Rust, solo ffi.rs permite unsafe acotado al ABI Windows x64 actualmente; Linux/otros targets y CPU sin AVX2 usan Rust. No manipular driver, ring0, sincronizacion o I/O desde NASM. No sube calidad por cambiar lenguaje.

| Hito | Dueño/consumidor | Prueba exigida | Estado |
| --- | --- | --- | --- |
| N01 | pack.rs, Vulkan mesh | bits exactos, canarios, A/B, RGB control | piloto verificado |
| N02 | conversion ASH/UV, loader/assets | limites de formato, NaN/Inf, indices, oraculo bytes | piloto verificado: CPU-ASH-02 |
| N03 | matrices/vectores, escena | precision y escala, CPU perfil medido | evaluado: conservar glam, CPU-MATRIX-03 |
| N04 | AABB/frustum, visibilidad | mismos IDs, sin falsos descartes, carga masiva | banco numerico verificado, runtime pendiente: CPU-FRUSTUM-04 |
| N05 | min/max y bounds | conservador exacto, negativos y extremos | piloto verificado: CPU-BOUNDS-05 |
| N06 | skinning/blend, animacion | pose y jitter, tolerancia artistica | pendiente |
| N07 | contacto/impulso, fisica | invariantes, estabilidad, reproducibilidad | pendiente |
| N08 | PCM mezcla/ganancia, audio | forma de onda, clipping, latencia | pendiente |
| N09 | bloques RGBA/canales, texturas | bytes exactos por mip y framebuffer | pendiente |
| N10 | decode/descompresion, assets | limites, truncamiento, salida exacta | pendiente |
| N11 | compactacion/reduccion, escena | orden, IDs y volumen de datos equiv. | pendiente |
| N12 | scratch/alineacion/reuso | presupuesto, ciclo, sin fuga de contenido | piloto N01 verificado |

Ley de promocion: primero medir el carril real; comparar Rust optimizado, Rust SIMD/reutilizacion y NASM con carga igual. Verificar ABI, deteccion de CPU, buffers desalineados, colas vacias, tails, limites y fallback sin toolchain. Si no hay mejora repetible, mantener Rust. Si gana el kernel pero no el tiempo total, seguir opt-in. Nunca prometer FPS por microbenchmark. Una unidad por commit y repositorio; preservar 1000 lineas y dependencias de hoja.
