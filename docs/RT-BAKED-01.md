# RT-Baked: irradiancia estática distante (contrato 0.1)

Propuesta de Eddi, 01/01: aprovechar el mundo estático no interactuable lejano para conservar decoración y calidad sin recalcular toda su iluminación. **No es aún una modalidad activada del motor.** Es una extensión del lightmap por sector con ray tracing offline, no duplicar el RT-LOD ni congelar el mundo.

## División por responsabilidad

| Dueño | Entrada | Salida |
| --- | --- | --- |
| Taller de contenido (Blender o CPU offline futuro) | Geometría estática, materiales, luces fijas, UV2, versión | Irradiancia difusa lineal precalculada, identidad del bake por sector, muestras y error |
| Loader | Payload, tamaño, hashes, presupuesto, prioridad LVC | Residencia versionada y retiro seguro. No cargar todos los lightmaps del mundo |
| Linterna Vectorial (plusd-lvc) | Distancia a la cota más cercana, tamaño proyectado, interacción/cambio | Selección gradual estático/dinámico, reserva previa y fallback |
| Vulkan | Material + irradiancia válida, luz y occlusores dinámicos | Lectura de lightmap y combinación sin duplicar AO, sombra o energía; especular/reflejo sigue actual |
| GPU-Audit + SUPER GRAFO | Timestamps, inventario de shader, VRAM | Medición A/B y dependencia verificable de la ruta que realmente se ejecuta |

## Reglas de admisión

1. Sólo geometría opaca, inamovible y no interactuable **en el intervalo certificado**. No inferir inmovilidad sólo de distancia: titanes lejanos, puertas, vehículos, escombros, explosiones y superficies que cambian siguen dinámicos.
2. No congelar la luz solar/clima, reflejos de cámara ni sombras de Rei. Hornear rebote difuso de fuentes estáticas separadas; cabe un conjunto de bases día/noche y mezcla con pesos definidos, sólo si la receta valida el espectro de condiciones. Si no hay base compatible, raster/sonda/RT dinámico.
3. El bake lleva hash de sector/geometría/materiales/luces/UV2 y versión de esquema. Si cambia cualquier dependencia, la nueva versión no es válida hasta regeneración. La oclusión dinámica no desaparece por ahorrar trabajo.
4. Corte por proximidad conservadora a la caja real y error proyectado, no por centro. Transición suave entre cerca/medio/lejos sin doble energía. La promoción de calidad admite previsión de velocidad y cámara; en teleport o falta de lightmap, ruta correcta dinámica sin esperar.
5. No hornear albedo ni metalness dentro de la irradiancia. AO no representa luz emitida. No usar UV de repetición del atlas 437 para lightmap único de la fachada; UV2 independiente y gutters correctos por mip.
6. Calidad inicial: validar primero una fachada mate estática en dos posiciones de cámara, segundo entorno día/noche, tercera prueba con decoración densa y sombra de Rei/titán fuera de pantalla. Captura A/A, A/B/B/A y comparativa del pase real, no sólo FPS. Rechazo si hay parpadeos, desajuste de energía, desoclusiones o VRAM superior al presupuesto.

## Base ya disponible y siguiente hito

`coast/probe_bake.rs` ya deriva sondas CPU al cargar, `present/irradiance.rs` usa máscaras y grillas conservadoras, `present/shadow_cache.rs` certifica reuso de imágenes y tiene sello estático, `present/software_rt/{lod,partition}.rs` decide geometría RT simplificada. Conservar esos dueños; no mover GameLogic a la GPU. El siguiente piloto debe medir irradiancia difusa de un banco estático original, generar dato de salida limitado, validar identidad y consumo, y comparar con el cálculo dinámico; después ampliar a fachadas lejanas de MERIDIAN. RT-Baked no implica que el objeto deje de dibujarse ni que la GPU no trabaje. No afirmar ahorro hasta medir el reemplazo y sus costes de memoria.
