# MASTER CPU — medición MCPU-P02.1

31/12/2026, 09:01 Lima. Estado: verde **local para medición corta**, amarillo
para sostenibilidad, portabilidad, atribución por subsistema y presupuesto.
No equivale a beta ni a requisitos mínimos del juego. Prueba aislada, no se
cambió el ejecutable instalado ni la partida principal.

## Método

- Windows, AMD Ryzen 5 5600X (6C/12T verificados), 16.309,59 MiB RAM visible,
  6.161,19 MiB disponible antes; RTX 3060 discreta 12.288 MiB nominal.
- Runtime M36 SHA-256 D9ABDBAF65E8ACCD104D2DD696FF589A7D828781233430A1524982B8921ED479
  (mismo hash después). Escenario aislado M01 Vigía de Ceniza.
- 1920x1080 swapchain confirmado; raster, superficie high, planar activo,
  sin límite del motor; 1800 cuadros presentados en 18,681 s, 96,36 FPS.
  Entrada fija, PLUSD_VK_VALIDATION=1 solicitado; no VUID/Validation Error
  observado en las salidas. Exit 0. No inferir p95/p99 desde la media.
- Get-Process: working set físico, privado comprometido y peak working set;
  CPU por delta de tiempo de proceso/(intervalo*12), hilo más ocupado por
  delta de tiempo de hilo/intervalo. Get-Counter: GPU Process Memory
  dedicada/compartida por PID, GPU Engine del PID (máximo de motores, no suma).
  NVIDIA-SMI: utilización y memoria global de dispositivo (incluye otros
  procesos). Muestreo aprox 1,7–2,4 s, sin afirmar simultaneidad exacta.
- 11 registros, arranque/fin incluidos. Tramo estable definido para análisis
  sec >=6 con contador dedicado válido: 7 muestras de 6,01 a 16,66 s.
  Excluir arranque y transición de salida de la media, conservar picos.
- Evidencia local no versionada: No incluye/MASTER-CPU/20261231-090121,
  evidence.json SHA-256
  86F34B838C49A979023068762AB2C5F474FE73B3583318730A8DF71761264EE0,
  run.log, stderr.log. Sin captura automatizada nueva; la captura del jugador
  previa mostró 117 FPS, GPU 86%, CPU 6% (ámbito del overlay no comprobado).
  No mezclar los dos contextos como si fueran una medición simultánea.

## Presupuestos observados y semáforo

| Recurso | Tramo estable (media; rango) | Pico observado / alcance | Estado |
|---|---|---|---|
| RAM física proceso | 290,38 MiB; 287,84–291,32 | 432,35 MiB peak working set | Verde local, ~1,78% RAM visible en media; no garantía de campaña |
| RAM privada comprometida | 481,33 MiB; 476,48–482,26 | 564,79 MiB máximo muestreado | Verde local; bajo techo propuesto de 4 GiB estándar; no es solo RAM residente |
| VRAM dedicada WDDM PID | 242,12 MiB; 238,02–247,65 | 247,65 MiB máximo muestreado | Verde local, ~1,97% de VRAM nominal; falta prueba contra heapBudget vigente |
| GPU compartida WDDM PID | 21,88 MiB | 21,88 MiB máximo muestreado | Verde local; no sumar sin comprobar solapamiento con RAM |
| CPU capacidad total del proceso | 2,19%; 1,94–2,44% | 9,37% intervalo inicial | Verde local; no equivale a tiempo crítico |
| Hilo más ocupado (normalizado a 1 lógico) | 24,74%; 21,51–28,92% | 33,72% intervalo inicial | Verde local, no saturación observada; falta perfil de funciones |
| GPU global NVIDIA | 80–88% | 88% máximo muestreado | Amarillo: alta actividad útil, no margen garantizado |
| GPU motor más ocupado del PID (WDDM) | 80,15%; 74,86–82,40% | 94,93% máximo muestreado | Amarillo: cuello GPU probable, no diagnóstico causal por pases |
| Cadencia | 96,36 FPS promedio de 1800 cuadros | 10,38 ms por cuadro en promedio | Verde local FPS medio; p95/p99, 30min, stutter pendientes |

La memoria GPU global antes del test fue 1150 MiB; durante las muestras
estables 1419–1423 MiB aproximadamente (también otros programas). No usar
la diferencia como atribución exacta de VRAM del juego. No sumar el working
set, memoria privada y memoria compartida. No confundir memoria nominal
y presupuesto de heap ni máximos muestreados con máximos continuos.

El banco de cuatro modelos infectados registra 86.415.621 bytes CPU
(~82,41 MiB) y 2.730.104 bytes GPU estimados (~2,60 MiB); no es todo el
consumo de texturas, mallas ni memoria virtual. El tamaño registrado de
datos CPU no implica que esos bytes estén todos residentes físicamente.
Audio: 1.871 callbacks, 8 sonidos completados, 0 errores/descartes en el log.
Se registraron cuatro modelos, ragdolls y VFX físico; no certifica todos los
Titanes ni todas las variantes del juego. Falta medir por dueño de memoria,
tareas CPU y timestamps de cada pase GPU para atribuir costos.

## Orden de trabajo y nivel de cumplimiento (MCPU 0.2)

| Carril | Cumple localmente | Próxima prueba / prioridad |
|---|---|---|
| P01 / MCPU01–03 | Topología 6C/12T real, perfil de diseño | Clasificador puro CPU/RAM/GPU/UMA y falta de datos; fixture 2–16C |
| P02 / MCPU02,16–17,19 | RAM/VRAM/CPU/GPU reales del PID y GPU global; tramo corto | Medidor Rust/host, p95/p99 de cuadro, per-thread y per-pass, tres recorridos |
| P03 / MCPU10–15 | GameLogic separado, visibilidad y director piloto; no LOD de simulación comprobado | 100/1000/10000 actores sintéticos, conservación offscreen, eventos y conteos |
| P04 / MCPU04–09,11–12,18,20–21 | Contratos de Loader y kernels aislados con evidencia previa | Pool/colas, admisión, deadlines, histéresis y determinismo 1/N workers |
| P05 / MCPU01,22 | Una máquina física Windows/RTX 3060 | PC 4C/8GB/VRAM baja, AMD/UMA, 8C/32GB y disipación; no emular rendimiento |
| P06 / MCPU23–24 | M36 reporta 192+83 pruebas y 600 cuadros 1080p; esta nueva muestra 1800 | M35 separado por regresión, revisar p95/p99 y 30 min; cuatro Titanes y campaña |
| P07 / MCPU03,19–24 | Perfiles de diseño; no comparación causal de política | A/B/A estándar vs entusiasta con mismo contenido y después densidad secundaria |

Prioridad 1: medir e instrumentar antes de distribuir CPU; las cifras indican
margen aparente para GameLogic/animación/Loader en el patio, no permiso
automático para saturar CPU. Prioridad 2: clasificador CPU y cola acotada.
Prioridad 3: detalle de simulación S0–S4, pruebas de carga con estado
persistente. Prioridad 4: streaming L08/L09 y atribución por dueño/proyección.
Prioridad 5: GPU por pase y estabilidad temporal, no sacrificar la estética.

Reglas nuevas MCPU25–32 (incorporadas a MASTER CPU 0.2):
25. Una instantánea de carga no prueba estabilidad; guardar duración, escena,
    resolución efectiva, binario, driver, flags y dispersión.
26. Separar muestra pico, promedio, reserva, presupuesto y memoria residente.
    La medición debe declarar ámbito global, proceso, hilo, heap o pase.
27. Registrar métrica ausente como desconocida; jamás sustituir por cero,
    diferencia global o tamaño de asset sin etiquetarlo.
28. Capturar fase de carga, fase estable, combate, cambio de sector y salida;
    medir liberación/retención prolongada, no solo consumo al inicio.
29. Cargar solo el trabajo útil hasta el plazo, aun si CPU queda ociosa;
    reservar margen para interrupciones, usuario y tareas críticas.
30. Aumentar densidad opcional solo si p95/p99, memoria y cola sostienen
    presupuesto; aplicar histéresis, no basarse en una muestra de utilización.
31. Separar entidades activas/simplificadas/agregadas, triángulos, draw calls,
    vértices VFX, sonidos y bytes por dueño. No inferir escala por FPS.
32. La captura del jugador es evidencia visual y de UX, no benchmark causal;
    conservarla separada de los experimentos controlados.
