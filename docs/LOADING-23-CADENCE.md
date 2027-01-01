# L23 / MASTER P02.5 - admisión temporal GPU opcional

01/01/2027. Autor: Eddi Andreé Salazar Matos.
Base fccdd33 (L22). Candidato optativo, no modifica la ruta normal.

## Observación del trayecto L22
MERIDIAN M81 privado, corredor sin combate, 720p high, 1320 cuadros,
modo UNCAPPED profile sin captura ni validation. MASTER de 60 Hz:
9 ventanas de 120 muestras correlacionadas, 1080 cuadros (120-1199).
CPU preparación p95 por ventana 6,753–7,491 ms; GPU pases p95
6,932–7,578 ms; intervalo p95 14,799–15,554 ms. Causa Unknown y
sin evidencia de presión de memoria correlacionada. No sumar percentiles.
Media de 21 muestras de pases (cada una 60 cuadros): sombras sol 1,274 ms,
agua/reflejo planar 0,445 ms, escena 2,497 ms, compose 2,492 ms,
historia 0,091 ms. No afirmar FPS comercial ni causa concluyente.
Evidencia: No incluye/L23-Master-20270101-104427/Profile.log.

## Contrato
PLUSD_LOADING_GPU_CADENCE_HZ=30..240 activa el candidato junto con
PLUSD_STREAM_ASYNC=1 y PLUSD_LOADING_GPU_STAGE=1. Sin la variable,
comportamiento anterior. La frecuencia objetivo no es FPS cap.
plusd-loading/gpu.rs es dueño de OptionalCadence; usa intervalos de
pared consecutivos entre llamadas a stream tras presentaciones avanzadas,
no dt simulado. Repeticiones/huecos o dato inválido cierran la puerta.

- Reabrir tras cuatro intervalos consecutivos <=75% del periodo objetivo.
- Cerrar en cuanto el periodo alcance 90% o se invalide el contador.
- La admisión comprueba además intervalo previo + reserva de subida <=90%.
  Reserva inicial 1500 us; retener máximo observado de subidas exitosas.
- Solo se evalúa si ya existe candidato de prerresidencia GPU.
  Esta puerta no limita decodificación CPU, actualización de juego,
  colisiones, subida obligatoria, activación de capas, ni retiro por fence.
- Se conservan las guardias existentes de memoria y capacidad;
  los contadores admitted/deferred corresponden a oportunidades de tiempo,
  no a recursos realmente admitidos por el presupuesto de heap.
- El intervalo previo es una señal conservadora de cadencia, no prueba
  de CPU o GPU limitante. No usarla para subir workers, no afirmar
  latencia física, ni decidir calidad de render automáticamente.

## Salida
39 pruebas de plusd-loading (incluye invalidación/histéresis/reserva),
244 del host. Comparar mismo Release con la puerta apagada y objetivo
75 Hz, mismo replay L22; no promover si la estabilidad global no mejora.
Validación Vulkan separada del modo de medición.


## Resultado del mismo binario Release
SHA256 9F8886BE7D2F30B7195674BB1CCFE4940B957A3CE7D59937AFCABA7F3394F05E.
A/B/B/A 1320 cuadros cada una, modo UNCAPPED measure, sin validation ni
captura; A GPU_STAGE sin puerta, B GPU_STAGE con objetivo 75 Hz.
El primer A se rechazó correctamente al recibir variable de Hz vacía;
se eliminó del entorno y se repitió, se conserva Invalid-A1.log.

| Modo | FPS instrumentados | p95 ms | p99 ms | >16,67 ms | Hits viaje | Act. GPU adelantada | Upload de cruce us |
|---|---:|---:|---:|---:|---:|---:|---:|
| A1 | 104.05 | 14.813 | 15.857 | 4 | 10/10 | 8 | 2812 |
| B1 | 103.37 | 14.777 | 16.218 | 10 | 10/10 | 0 | 7570 |
| B2 | 103.71 | 14.897 | 15.712 | 6 | 10/10 | 0 | 7611 |
| A2 | 103.58 | 14.804 | 15.317 | 1 | 10/10 | 8 | 2652 |

B: 597 observaciones diferidas en ambas pasadas, cero autorizadas por
tiempo; son reconsideraciones por cuadro, NO 597 assets. Mantiene
los 38 IDs iniciales y 10 activaciones de tránsito en orden.
No mejora sostenida de p95/p99; a 75 Hz el objetivo 13,33 ms es más
estricto que el p95 observado, y el gate actúa conservadoramente.
No promover como ajuste por defecto ni afirmar aumento de FPS.

Validación Vulkan separada 1320 cuadros a cada objetivo. 30 Hz:
10 oportunidades de tiempo admitidas, 0 diferidas, 8 activaciones GPU,
10/10 hits CPU. 75 Hz: 0 admitidas, 597 diferidas, 0 activaciones GPU,
10/10 hits CPU. Mismos IDs; ningún VUID/SYNC-HAZARD/Validation Error
observado. 7920 cuadros candidato, de ellos 2640 con validation;
1320 adicionales del perfil previo L22. 39 tests del crate, 244 host,
Clippy limpio y Release. SUPER GRAFO 6 archivos/6 enlaces del Loader,
56/55 de coast, sin ciclos en esos alcances, aviso cache 183.
Los presupuestos de staging no equivalen a RAM o VRAM residente.

El resultado es infraestructura optativa validada, no una mejora
de FPS comprobada. Siguiente: estudiar coste de composición y escena
con calidad A/B, gate más fino que correlacione trabajo opcional,
política de memoria fresca y presupuesto real de MASTER, sin duplicar
la lógica existente ni inferir cuello de botella de porcentajes.
