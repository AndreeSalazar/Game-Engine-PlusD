# RT de relevancia artística — regla de PlusD (01/01/2027)

**Principio:** máxima calidad artística percibida con el menor coste necesario, sin
sacrificar estabilidad. El ray tracing software es un recurso selectivo, no una
obligación global. El Director protege la intención visual de cada escena.

## Reglas

1. Raster/PBR es la base universal, incluidos sol, sombras generales y materiales.
   Usar reflejos planares, SSR, sondas y AO cuando reproduzcan la intención artística.
2. RT-Baked conserva irradiancia estática validada de edificios y luces fijas;
   pasar por el contrato de identidad, residencia, invalidación y transición existente.
   Elementos móviles, reflejos dependientes de vista y luz variable conservan rutas actuales.
3. El RT software en tiempo real se reserva a contribuciones donde mejora la lectura
   de la imagen: neones, color indirecto, luces focales, anomalías, VFX y materiales
   cuya respuesta no pueda aproximarse con suficiente calidad por una técnica barata.
4. El contenido declara relevancia ordinaria, destacada o crítica de presentación.
   No introduce nombres de personajes, lore ni reglas de juego dentro del motor.
   La relevancia es una prioridad, no una autorización ilimitada de coste.
5. El Director de luz espacial combina relevancia autorada, cobertura e influencia
   proyectadas, contraste, receptor visible, movimiento previsto y coste medido.
   Una fuente fuera de pantalla puede afectar una superficie visible: no descartarla
   exclusivamente por orientación de cámara. No seleccionar por distancia sola.
6. RT-LOD reduce rayos y geometría de intersección donde el error esté acotado;
   mantener emisores y oclusores relevantes. RT no sustituye luz directa ni duplica
   energía de Raster, SSR, sondas o lightmaps.
7. La CPU prepara prioridades, recursos y presupuestos; la GPU ejecuta el trabajo
   seleccionado. No forzar transferencias ni sincronizaciones por cada fotograma.
8. Mantener límites por perfil, historial estable, histéresis y mezcla gradual;
   ante presión bajar primero efectos poco relevantes, después muestras y alcance.
   Si no existe recurso válido, usar una alternativa raster actual inmediatamente.
   No quitar luces visibles al girar la cámara ni inventar parpadeos por ahorro.

## Responsables, sin duplicar crates

- Director de luz espacial: prioridad, relevancia y selección de luces.
- plusd-lvc/RT-Baked: proximidad, previsión, transiciones y residencia solicitada.
- Loader: admisión y retiro seguro de recursos versionados.
- Vulkan/RT-LOD: representación, rayos, composición y alternativas.
- GPU-Audit + SUPER GRAFO: coste por pase, trazabilidad y evidencia de dependencias.
- Contenido: intención artística, prioridades y clases de material; no lógica dentro del renderer.

## Criterio de promoción (pendiente de implementación)

Comparar una escena original con neón, exterior e interior, lluvia/piso húmedo,
oclusores móviles, giro rápido y luces fuera de campo. Registrar Raster (referencia),
RT selectivo y RT-Baked híbrido bajo el mismo recorrido y resolución. Medir
GPU p50/p95/p99, VRAM, continuidad temporal y capturas A/A y A/B/B/A.
Proteger iluminación y color focales, bordes, sombras y reflejos; rechazar si
la calidad perceptible empeora o si aumenta el coste completo sin beneficio artístico.
Objetivos configurables de intervalo: 16,67 ms a 60 Hz, 13,33 ms a 75 Hz,
8,33 ms a 120 Hz. No son resultados medidos ni requisitos certificados.
No promover por FPS medio solamente; conservar un modo raster accesible.

Contratos relacionados: [RT-Baked](RT-BAKED-01.md), [RT-LOD](RT-LOD.md),
[Director de luz espacial](DIRECTOR-LUZ-ESPACIAL.md), [GPU-Audit](GPU-AUDIT-01.md).

Estado: regla de diseño acordada, aún no habilitada como algoritmo global.
