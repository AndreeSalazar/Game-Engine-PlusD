# MASTER CPU E02/E03 - despacho y detalle de simulación (laboratorio 0.1)

31/12/2026. Autor: Eddi Andreé Salazar Matos. Implementación aislada del
host, no activada en VOID WORLD. Continuación de [P01](MASTER-CPU-P01.md).

Consume lotes genéricos, prioridad, plazo, generación, coste estimado,
admisión P01 y señales de interacción. Entrega cola/salida CPU inmutable,
rechazos explícitos y nivel S0–S4. Dueño: src/master_cpu/{dispatch,simulation,exercise}.rs.
Existen para distinguir trabajo pequeño que debe permanecer serial de trabajo
costoso apto para paralelismo, sin modificar GameLogic, el renderer ni el
directorio del juego. Salida: pruebas de CPU y banco determinista; integración
real pendiente.

## Reglas ejecutadas
- Pool persistente acotado a 16, un inbox y un resultado por worker; duerme
  en recv, no usa afinidad global ni prioridades especiales. Creación de
  hilos no ocurre por entidad. Un lote debe ser acotado y terminar. Shutdown
  espera lotes en vuelo; cancelación cooperativa interna aún pendiente.
- Cola de hasta 4096 metadatos, prioridad primero, luego plazo e ID.
  Urgencia puede desplazar solo especulación y entrega el ID desplazado.
  Saturación, duplicado en cola, coste inválido y generación vieja se
  rechazan. Generaciones invalidan resultados viejos al publicar. La
  publicación ordenada del conjunto completo sigue siendo contrato del
  consumidor; no se certifica aún deduplicación en vuelo ni cancelación
  dentro de tareas ni reserva efectiva de plazo. El presupuesto usa
  estimaciones, no un cronómetro que pueda detener un lote.
- Elegir serial si no hay mediciones válidas o menos de dos workers. Solo
  recomendar pool si coste paralelo estimado (serial/workers + sobrecoste)
  mejora por al menos 10%; calibrar por tarea, no por recuento invariable.
- S0 crítico cada tick; S1 30 Hz/60 Hz, S2 10/15 Hz, S3 5/10 Hz a tick fijo
  de 60Hz (estándar/entusiasta), S4 sin decisiones individuales, remoto por
  evento/sector. Democión tras tres señales consecutivas, promoción inmediata;
  visibilidad no anula proximidad futura ni criticidad. No implementa aún
  persistencia de población, colisión, física, IA o estado de GameLogic.

## Ensayo sintético
Ryzen 5600X 6C/12T, Rust release -O, 4 workers persistentes, 10 lotes,
120 ticks simulados por individuo, cambio de POV cada 30 ticks. Repetición
3 veces en proceso nuevo, primero serial, después pool, tiempo pared
incluyendo espera de diagnóstico. Misma suma de decisiones críticas y
opcionales y mismos histogramas/checksum en ambas rutas. No es 120 cuadros
presentados, ni prueba de GPU, ni coste real por fotograma.

| Individuos sintéticos | mediana serial (us) | mediana pool (us) | ruta preferida del banco |
|---:|---:|---:|---|
| 100 | 50 | 1626 | serial |
| 1000 | 464 | 1607 | serial |
| 10000 | 4648 | 2128 | pool (~54,2% menor) |

En 10.000, 1.200.000 evaluaciones sintéticas de detalle, 12.000 decisiones
críticas y 144.394 opcionales; checksum 28.924.461.024 igual. El banco
clasifica también los elementos críticos en los lotes para cotejar resultados;
en runtime esos ticks nunca se delegan a una cola opcional. La espera de
diagnóstico contribuye al tiempo pool y los costes son orientativos para este
algoritmo. El tiempo de los 120 ticks completos no equivale a tiempo por cuadro.
Un millón remoto es ejemplo aritmético de 1000 conteos * 1000, no un millón
de enemigos simulados. Próximos: snapshots persistentes/IDs, integración con
consumidor real, P02 p95/p99 por componente, admisión/cancelación, A/B/A,
comparación con el pool atlas existente antes de activar otro pool en juego.

Pruebas: 38/38 totales, Clippy con -D warnings y diagnóstico release OK.
Ejecutar igual que P01 con --exercise; la CLI actual no altera ajustes de
Windows ni abre Vulkan. El código no usa dependencias nuevas ni unsafe.
