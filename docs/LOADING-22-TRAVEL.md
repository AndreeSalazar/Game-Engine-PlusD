# L22 - examen de recorrido y trazabilidad de activaciones

01/01/2027. Autor: Eddi Andreé Salazar Matos. Base L21 3aa48c1.
Una malla lista en CPU no equivale a una malla residente en Vulkan.
La precarga GPU sigue optativa: anticipar coste no garantiza menor p99.

## Banco real (copia de MERIDIAN M81)
La primera pasada estática no atravesó sectores; no cuenta como prueba
de recorrido. Copia independiente sin combate, salida x=72 m, z=56,2 m,
cámara y geometría originales, obstáculos conservados, velocidad válida
de estrés 6 m/s, entrada reproducida adelante/atrás/adelante. No
afirmar que es el episodio jugable completo. Mismo L21 Release y 720p
raster alto, 1320 cuadros por pasada, 120 de calentamiento, 1199 muestras.
Todos los 38 IDs iniciales y 10 activaciones posteriores (con reentradas)
conservados en el mismo orden; 10/10 hits CPU en cada ejecución.
A: solo precarga CPU; B: GPU_STAGE=1 y mismos demás parámetros.

| Modo | FPS instrumentados | p95 ms | p99 ms | >16,67 ms | Hits CPU en viaje | Activaciones GPU adelantadas | Upload síncrono en cruce, us |
|---|---:|---:|---:|---:|---:|---:|---:|
| A1 | 81.15 | 17.678 | 19.420 | 262 | 10/10 | 0 | 8744 |
| B1 | 77.85 | 18.464 | 20.564 | 285 | 10/10 | 8 | 2730 |
| B2 | 78.45 | 18.404 | 20.813 | 299 | 10/10 | 8 | 2798 |
| A2 | 78.98 | 18.012 | 20.667 | 230 | 10/10 | 0 | 8176 |

5280 cuadros, ausencia de VUID/SYNC-HAZARD/Validation Error observado.
GPU payload máximo adicional en B 2209644 B, no residencia física.
El tiempo de subida en el cruce se reduce, pero el p95/p99 de cuadro
no mejora repetidamente; no promover GPU_STAGE por defecto.
El objetivo de p95 <=16,67 ms aún no se cumple en este trayecto.
Evidencia privada No incluye/L22-Travel-20270101-103620.

## Instrumentación
Añadir frame (contador de presentaciones, puede repetirse tras reintento)
y phase (initial si frame 0, travel de otro modo) al registro existente
C07_STREAM. C07_RELEASE marca el retiro solicitado, no liberación física
confirmada. C07_GPU_STAGE/ACTIVATE/REVOKE ahora también indican frame.
No leer la posición inicial para deducir la fase: al volver al mismo punto
seguiría siendo un evento de viaje. No añadir consultas GPU ni cambiar
decodificación, memoria, simulación, resolución o calidad. El analizador
de logs rechaza falta de viaje real, mezclas de etiquetas, faltas de
muestras y errores; --legacy es explícito para los registros previos.

tools/validation/loading_route_report.py LOG1 LOG2 ...
El caso reproducible usa PLUSD_LOADING_REPLAY=stress,
PLUSD_VK_ENCUENTRO=1, PLUSD_VK_ENTRADA_FIJA=1,
PLUSD_STREAM_ASYNC=1, PLUSD_LOADING_COLD_PIPELINE=1,
PLUSD_LOADING_AUDIT=1, PLUSD_FRAME_PACING=1, PLUSD_VK_FRAMES=1320.
Exige proyecto de laboratorio con nombre QA-Loading-Corridor.
No cambiar la misión ni supeditar física/cámara a carga GPU.
Siguiente: medir trabajos opcionales por frame y presupuesto de tiempo,
usar telemetría MASTER CPU/GPU existente y una admisión con histéresis.


## Cierre de etiquetas
Release SHA 1F51E7DE3C08EFE94926F1B293D6C10A7E6735E5B8CE9F39BBB9C2C5E6AD0CBB.
244 pruebas del binario, Clippy limpio, Release correcto.
1320 cuadros adicionales, 10/10 hits, 8 activaciones GPU, 5 retiros
solicitados, mismos IDs que B1. El log identifica los frames
158, 184, 189, 190, 250, 347, 1184, 1189, 1190 y 1250.
Sin errores Vulkan observados. Reportes ABBA-report.json (legacy)
y Tagged-report.json (etiquetas requeridas). Ninguna promoción de su
política GPU ni cambio de Runtime oficial.
SUPER GRAFO cotejó el carril coast (56 archivos, 55 dependencias,
cero ciclos en ese alcance; aviso de cache local 183).
