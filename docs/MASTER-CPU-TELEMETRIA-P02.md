# MASTER CPU P02.2 - ventanas de telemetría correlacionadas

Fecha: 31/12/2026. Autor: Eddi Andreé Salazar Matos.
Piloto CPU del host, **no captura GPU ni activa la política en el runtime**.
Complementa [medición P02.1](MASTER-CPU-MEDICION-01.md) y [P01](MASTER-CPU-P01.md).

Consume cuadros correlacionados (ID monotónico, intervalo de presentación,
CPU crítica, GPU por timestamps, causa acreditada externamente, presión y
margen de memoria verificados). Entrega p50/p95/p99/máximo por métrica,
recuento de ventanas fuera de plazo y decisión de admisión. Dueño:
src/master_cpu/telemetry.rs y binario de diagnóstico plusd-master-profile.
Sin asignación por muestra: arreglo de 120; cálculo de percentiles al cierre.
No sumar CPU y GPU porque pueden solaparse. CPU global % y GPU global %
no identifican causa. Una muestra ausente conserva métricas conocidas pero
invalida la causa conjunta. Causa mixta queda desconocida; margen verificado
requiere datos CPU/GPU completos y ambos p95 <70% del plazo, sin presión.
Repeticiones, huecos y valores cero reinician ventana y racha del controlador.
Presión válida provoca pausa opcional inmediata, incluso antes de 120 muestras.
Tras recrear dispositivo/reiniciar contador se requiere nuevo Probe. La fuente
GPU/CPU correlacionada, heaps frescos y presión real siguen siendo trabajo P02.

Prueba: mismo comando rustc y clippy-driver de P01. 47 pruebas OK, 9 nuevas
de P02.2, Clippy -D warnings. Ventana sintética 120 muestras: intervalo p50
10.060 us, p95 10.114 us, p99 10.119 us; CPU p95 4.000 us; GPU p95 8.000 us;
causa desconocida, 0 tardíos. Son datos inyectados, no métricas de juego.
El ensayo incluye huecos/replay, causa mixta o incompleta, presión inmediata,
límites y percentil nearest-rank, y pérdida de muestras entre ventanas altas.
No reemplaza P02.1 real ni asegura ahorro de FPS.
Siguiente puerta: enlazar medición real del carril frame_pacing/queries al
contrato sin readback bloqueante, luego A/B/A y consumidor E02.


Continuación: [P02.3, conexión Vulkan real y A/B/A](MASTER-CPU-TELEMETRIA-P03.md). La fuente de presión y causa, carga extensa y consumidor E02 permanecen pendientes.
