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

## 0.2: híbrido interior/exterior, contrato ejecutable

`plusd-lvc::rt_baked` es la autoridad de política visual, no de colisiones. Cada sector tiene estado y pareja revisión-identidad de bake (sector/generación/lighting_basis/recipe). El host proporciona el resultado de ocupación de un volumen interior **después** de resolver contacto físico. `Inside` y `Unknown` fuerzan dinámica o raster actual si aún no hay recurso; una caja de render o cámara dentro de ella aumenta prioridad, pero jamás declara que Rei está dentro. Una interacción exterior activa la misma prioridad. Materiales móviles o dependientes de vista no se admiten; bake no válido fuerza dinámica/fallback.

Política inicial de banco: cerca ≤5 m de la cota conservadora más próxima (jugador o cámara) = peso dinámico 1, de 5 a 20 m mezcla smoothstep conservando la energía difusa; ≥20 m bake si válido y sin interacción. A 32 m o cuando el segmento previsto atraviesa la cota expandida se pide precarga; se conserva detalle dinámico durante democión de hasta 0.5 s y se emite permiso orientativo de retiro sólo cuando peso cero, sin demanda prevista. Teleport, tiempo inválido, geometría incompatible o historial perdido solicitan dinámica inmediata. Loader decide residencias/fences; estos números son de prueba, no perfil global. La transición de apariencia no modifica malla de colisión, puertas, física ni lógica del juego.

Prueba Rust: 49 pruebas LVC (11 nuevas), Clippy limpio; 3 pruebas host `rt_baked_interaction` combinan `plusd-physics::collision::sweep_axis` con ocupación de un volumen interior autorado. Pared impide pasar y el jugador sigue fuera, puerta libre permite entrada y activa todo, falta de recurso dentro conserva fallback actual, cámara libre no inventa ocupación. Simulación 3000 ticks entrada/salida con precarga retardada: 1515 baked, 790 híbrido, 695 dinámico, 0 fallback en recorrido anticipado; prueba separada verifica fallback cuando falta un recurso. 1501 posiciones de rampa y 31 pasos de democión, límites y generaciones verificados.

Comandos `cargo test --offline --locked -p plusd-lvc`, `cargo clippy --offline --locked -p plusd-lvc --all-targets -- -D warnings`, `cargo test --offline --locked --no-default-features --features vulkan-preview --test rt_baked_interaction -- --nocapture`. **No se ha conectado al renderer todavía:** no hay archivo real de irradiancia, ni ahorro GPU medido, ni se han cambiado colisiones oficiales. Próximo: banco de dos zonas con campo difuso horneado y recepción dinámica real, usar GPU-Audit 0.2 para comparación.

## 0.3: primer bake Vulkan, resultado y control de geometría (laboratorio)

Rama `lab/rt-baked-probe-01` b57aff3: bake CPU del campo de 16 sondas con oclusión por AABB, material óptico mate, 10 capturas 1080p, A/B máximo 2 RGB8, noche/lejos e híbrido máximo 1. Control cero modifica 434.204 píxeles, cero VUID. Regresión 437 máximo 1. A/B/B/A con malla idéntica: GPU total 7.78895→7.15865 ms (-8.09%), escena 3.63735→2.9598 ms. Pero el control de 4 triángulos dinámico reproduce el resultado y es más barato que el bake por vértice denso (6.7519→7.04825 ms, +4.39%). El coste geométrico consume el beneficio: conservar el piloto en rama local, NO promover shader temporal. Siguiente ruta: lightmap lineal independiente con UV2 sobre geometría mínima. [Informe detallado en esa rama: RT-BAKED-PROBE-01.md].
