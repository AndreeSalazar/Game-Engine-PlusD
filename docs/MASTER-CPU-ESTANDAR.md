# MASTER CPU 0.2 — estándares de equipo y simulación adaptativa

Fecha: 31/12/2026. Estado: **amarillo — contrato de diseño; política adaptativa aún no implementada ni certificada**.
Autor del motor: Eddi Andreé Salazar Matos. Carril H4/H5, independiente del director M35.

## 1. Referencia de mercado, no requisitos comerciales

Encuesta voluntaria Steam, noviembre 2026, datos consultados el 31/12/2026.
Son distribuciones marginales; no permiten deducir cuántos jugadores tienen
simultáneamente cierta CPU, RAM y GPU. La cantidad de núcleos no mide IPC,
frecuencia sostenida ni rendimiento de juego. No representa todo el mercado PC.

| Métrica | Categoría | Proporción |
|---|---|---:|
| CPU, Windows | 4 núcleos físicos reportados | 11,53% |
| CPU, Windows | 6 | 27,93% |
| CPU, Windows | 8 | 28,98% |
| CPU, Windows | 6 + 8 (suma de categorías disjuntas) | 56,91% |
| CPU, Linux | 4 | 30,48% |
| CPU, Linux | 6 | 20,58% |
| CPU, Linux | 8 | 27,20% |
| RAM, combinado | 8 GB | 7,26% |
| RAM, combinado | 16 GB | 41,39% |
| RAM, combinado | 32 GB | 37,38% |
| VRAM, combinado | 2 / 4 / 6 GB | 2,71 / 5,62 / 7,11% |
| VRAM, combinado | 8 GB | 35,01% |
| VRAM, combinado | 12 / 16 GB | 20,81 / 17,07% |
| Pantalla principal, combinado | 1080p / 1440p / 4K | 49,92 / 22,25 / 5,11% |

Fuentes:
- Valve, [CPU física](https://store.steampowered.com/hwsurvey/cpus/).
- Valve, [encuesta hardware](https://store.steampowered.com/hwsurvey/hw/).
- Microsoft, [topología de procesador](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-getlogicalprocessorinformationex).
- Khronos, [presupuesto de memoria por heap](https://registry.khronos.org/vulkan/specs/latest/html/vkspec.html#VkPhysicalDeviceMemoryBudgetPropertiesEXT).

Objetivo: raster funcional como base, 60 FPS como objetivo estándar; 1080p
primero, no declarar 1080p60 mínimo hasta validación física. 2 GB VRAM / GT 1030
es hipótesis de gama baja, no compatibilidad certificada. Las GPU integradas
comparten memoria: no sumar RAM y VRAM como capacidad independiente.

## 2. Perfiles iniciales (hipótesis que requieren calibración)

No sustituye los presets gráficos existentes; perfiles CPU, memoria y gráficos
se eligen por separado, porque una CPU potente puede acompañar una GPU modesta.

| Perfil CPU | Banco de referencia | Workers de simulación iniciales/máximos | Trabajo opcional por cuadro a 60 Hz (tiempo pared) |
|---|---|---|---:|
| Compatibilidad | 4C/4–8T; 8 GB RAM; GPU 2–4 GB | 1–2 / 3 | 1 ms |
| Estándar (default) | 6C/12T o 8C; 16 GB RAM; GPU 6–8 GB | 2–4 / 6 | 2 ms |
| Entusiasta (opt-in) | 8–12C; 32 GB RAM; GPU 12–16 GB | 4–6 / 10 | 4 ms |
| Extremo (laboratorio) | 12C+; 32–64 GB; GPU 16 GB+ | calibración, límite 16 | 4 ms inicialmente |

La máquina de desarrollo (Ryzen 5600X 6C/12T, RTX 3060 12 GB) cruza
categorías: CPU estándar y GPU con capacidad de memoria superior; no se activa
automáticamente el modo entusiasta. RAM visible medida: 16.309,59 MiB; véase MCPU-P02.1. No asignar tantos
workers disponibles que desplacen carriles críticos. Inicial: reservar al menos
2 lógicos fuera del pool; limitar por disponibilidad del proceso, dejar margen
para audio/ventana/render y no crear un pool por subsistema. En 1–2 lógicos,
fallback serial cooperativo. SMT no equivale a doblar capacidad; híbridos
requieren comprobar clases de eficiencia y rendimiento sostenido.

Presupuesto cuadro: 60 Hz 16,67 ms; 75 Hz 13,33 ms; 120 Hz 8,33 ms; 144 Hz
6,94 ms. Presupuesto opcional escala con el periodo, no por FPS alcanzado
instantáneo. CPU/GPU pueden solaparse; no sumar sus tiempos como si fueran
seriales. Son límites iniciales de carga opcional, no un permiso para retrasar
el tick crítico. Medir trabajo CPU acumulado y camino crítico por separado.

| Memoria instalada (banco) | Techo inicial de RAM privada del juego (objetivo, no reserva) | GPU local: techo aproximado |
|---|---:|---|
| 8 GiB | 2 GiB | 2–4 GiB: <= 70% de presupuesto vigente |
| 16 GiB | 4 GiB | 6–8 GiB: <= 75% |
| 32 GiB | 8 GiB | 12–16 GiB: <= 80% |
| >=64 GiB | 12 GiB a medir | <= 80%, sin llenar por llenar |

Tomar el menor del techo del perfil, margen real de memoria disponible y
presupuesto vigente del dispositivo. Ante presión, reducir anticipación,
recursos opcionales y capas de detalle; nunca liberar un recurso en vuelo.
No usar VRAM nominal como presupuesto. Sin extensión de presupuesto, modo
conservador y límites probados; sin estimación fiable, abstenerse de ampliar.

## 3. Linterna Vectorial de simulación (detalle independiente de render)

| Nivel | Criterio | Frecuencia inicial estándar | Entusiasta |
|---|---|---|---|
| S0 | Rei, interacción, contacto y peligro inmediato | tick crítico fijo del juego | igual |
| S1 | vecinos capaces de interactuar pronto; visibles o no | decisiones 15–30 Hz | 30–60 Hz |
| S2 | sector local sin interacción inmediata | 5–10 Hz | 10–15 Hz |
| S3 | lejanos con consecuencia local futura | 1–5 Hz | 5–10 Hz |
| S4 | sectores remotos | estado agregado/eventos | igual, más resolución si sobra |

Las frecuencias son de decisiones opcionales, separadas del tick de física y
presentación; Rei conserva el estilo 24 FPS de pose, mundo/presentación fluida.
Frustum, oclusión y distancia no son criterios exclusivos: proximidad futura,
sonido, misión, contacto, trayectoria y consecuencias elevan prioridad.
No desaparecer enemigos al girar cámara ni congelar impactos fuera del POV.
Agregar población remota por sector (conteos, estado y eventos persistentes)
sin reservar una entidad completa por cada individuo. Rehidratar con IDs
estables, semilla y conservación de estado; no cambiar resultados de gameplay
solo por un preset. Distinguir individuos activos, renderizados y agregados.

## 4. Leyes (MCPU01–MCPU24)

1. Detectar topología real, límites del proceso, clases de eficiencia, ISA
   soportada, RAM disponible, GPU/capacidades Vulkan, presupuesto por heap y
   almacenamiento; sin inferir potencia solo de nombre o GHz.
2. No usar el porcentaje global CPU como criterio suficiente. Medir hilo
   crítico, p95/p99, tiempo GPU, esperas, colas y utilización individual.
3. Preset estándar seguro al desconocer hardware. Entusiasta opt-in;
   selección manual y reglas de adaptación documentadas.
4. CPU coordina datos, simulación y preparación; GPU representa. No duplicar
   cálculos de skinning/visibilidad por intuición.
5. Pool acotado único, trabajadores durmientes cuando no hay tarea, sin spin
   permanente, afinidad rígida ni prioridades realtime.
6. Respetar el hilo de ventana/render, audio y sistema: no ocuparlos con
   trabajos que puedan esperar. Reservas por carril, no núcleos exclusivos.
7. Dividir trabajos en lotes pequeños con deadlines; punto seguro de
   cancelación; trabajo fuera del camino crítico diferible.
8. Prioridad: entrada y simulación crítica > publicación de escena/audio
   > carga urgente > detalles de NPC > precarga especulativa.
9. Separar física/tick determinista y presentación. No modificar tiempos
   de interacción, daño, misión o progresión según la tasa de render.
10. Preservar reglas de juego en GameLogic; PlusD ofrece contratos genéricos.
11. Sistemas por datos; lotes contiguos, reutilización de buffers y locales
    del worker. No generar hilos, asignaciones ni locks globales por entidad.
12. Publicación en tick/barrera explícita; lectores reciben snapshots
    inmutables; resultado tardío lleva generación y puede descartarse.
13. Modelo de detalle de simulación S0–S4 separado del render; la cámara no
    determina la única verdad del mundo.
14. Promoción anticipada por proximidad, misión o interacción; degradación
    con histéresis, sin estados saltados, pérdida de identidad o pop visual.
15. Persistencia de sectores: conteos/IDs y eventos independientes del LOD.
16. Límites de RAM y VRAM independientes para GPU discreta; en UMA considerar
    el presupuesto compartido sin contar los mismos bytes dos veces.
17. Medir RAM física (working set), privada comprometida, pico y evolución;
    memoria GPU dedicada/compartida y heaps, no confundir métricas.
18. Streaming con cuotas de I/O/descompresión/subida por cuadro; generaciones,
    presión, cancelación y fences; no esperar al SSD en el hilo render.
19. Si GPU limita, reducir trabajo gráfico opcional; si CPU limita, reducir
    decisiones/precarga secundarias; nunca bajar fidelidad crítica por reflejo.
20. Ventana móvil de 120 cuadros y datos válidos; piloto: reducir un escalón
    si p95 supera 90% del plazo durante dos ventanas, recuperar un escalón
    únicamente si p95 <70% tres ventanas y quedan recursos. Auditar causa;
    si GPU es el límite no reducir CPU por defecto. Sin datos mantener.
21. Bajo presión de memoria o caída de presupuesto, detener admisión opcional
    inmediatamente; recuperación pausa/reintento según contrato, no OOM a ciegas.
22. Sin cambios de driver, frecuencias, afinidad global ni prioridad OS.
    Telemetría local optativa y bounded, no datos enviados al exterior.
23. Todo kernel NASM sigue la regla A/B y fallback Rust existente.
24. No promocionar por máximo instantáneo de FPS ni por recuento artificial;
    exigir equivalencia jugable, p95/p99, memoria, estabilidad y frío/caliente.

## 5. Examen y propiedad de carriles

- Consume: capacidad/afinidad, telemetría CPU/GPU/RAM/SSD, escena,
  demanda de trabajos y deadlines. Entrega: perfil resuelto, cuota de
  workers, límites y razones de prioridad. Propiedad: composición del host;
  contratos existentes de plusd-loading, plusd-game, plusd-animation,
  plusd-visibility, backend Vulkan. No abrir otro crate sin consumidor.
- P01: prueba de clasificación pura con 2/4/6/8/12/16C, SMT, híbrido, UMA,
  memoria desconocida, presupuestos variables, afinidad restringida.
- P02: instrumentar captura local por hilo, CPU crítico, GPU, RAM privada y
  working set, I/O, colas y p50/p95/p99. Medir patio AXIOM, combate/resonancia,
  sector denso, cambio de cámara y recorrido. 3 carreras A/B/A de 10 minutos,
  mismo binario/configuración/escena, calentamiento documentado.
- P03: simulación sintética de 100/1000/10000 entidades activas cambiando POV;
  publicar cuántas realmente se actualizan y cuánto cuesta cada tick.
  Escalado remoto hasta millones solo como agregados, no entidades activas.
- P04: contratos de prioridad, saturación, cancelación, fallos I/O, caída de
  presupuesto, transición S0–S4, persistencia y determinismo con 1/N workers.
- P05: verificar CPU real de 4, 6 y 8+ núcleos y al menos una GPU AMD/iGPU y
  baja VRAM distinta. Limitar hilos/RAM en un equipo no emula su rendimiento.
- P06: regresión de M31/M35, F3, hitos, animaciones, imagen, audio y Vulkan
  sin VUID; sostener 60 objetivo con p95 <=16,67 ms y p99 reportado,
  sin pérdida de progreso ni crecimiento de memoria sostenido.
- P07: comparar perfil estándar vs entusiasta a la misma carga y calidad;
  luego comparar capacidad de aumentar densidad secundaria sin variar
  eventos críticos. Solo promover con evidencia reproducible.

Primer paso: P01 y P02. M35 tiene su propio examen de regresión; no mezclar
las modificaciones ni sustituir el Runtime oficial hasta pasar sus gates.

## 6. Ampliación 0.2: medición y leyes 25–32

[MCPU-P02.1](MASTER-CPU-MEDICION-01.md) contiene ocho reglas adicionales de evidencia, resultados de RAM/VRAM/CPU/GPU medidos en el proceso y prioridades por carril. El [clasificador P01](MASTER-CPU-P01.md) y [piloto de despacho y S0-S4](MASTER-CPU-DESPACHO-01.md) se verificaron en laboratorio. Falta conectar telemetría y consumidores reales.
