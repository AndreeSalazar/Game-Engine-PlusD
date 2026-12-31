# ESTABILIDAD DURA 01 - examen de resistencia continuo
31/12/2026. Autor Eddi Andreé Salazar Matos.

tools/validation/plusd_soak.py controla un único proceso de laboratorio
Vulkan, no reinicia el motor ni altera el juego oficial. Repite la ruta
QA-LVC-Field de 16 objetos y giros cada 480 cuadros, sin capturas en
el examen largo. Límite explícito de cuadros y 10–3600 s solicitados.
El supervisor registra status.json, process_samples.json, presupuesto
de heaps Vulkan, asignaciones/liberaciones, y retiros por fence.
stop.request detiene exclusivamente el proceso del examen. Temperatura
global >=85°C en tres consultas sucesivas o timeout interrumpe sin
declarar aprobado. El monitor no modifica drivers ni frecuencia.

PLUSD_SOAK=1, PLUSD_SOAK_HZ y PLUSD_SOAK_WINDOW habilitan estadísticas por
ventanas acotadas; no se reservan vectores por toda la sesión. p99
máximo de ventanas no es p99 agregado global. La puerta estricta de
120 Hz exige p99<=8,333 ms, se registra aparte del fallo severo >16,667 ms
y de la tolerancia exploratoria de +1 ms. Warmup de 120 cuadros.
PLUSD_VK_BUDGET_EVERY reduce consultas a intervalos de cuadros y
PLUSD_FENCE_RETIRE_ONLY omite eventos ordinarios del fence pero
conserva epochs y liberaciones. Las rutas normales no cambian por defecto.
La medición instrumentada no certifica FPS de producción ni pantalla
física de 120 Hz; memoria privada (commit), working set, heap budget y
VRAM global NVIDIA son métricas diferentes. El presupuesto no prueba
residencia física; al cerrar se exige contabilidad alloc/free completa.
La comparación de medianas tras estabilización y al final ayuda a
detectar crecimiento, no garantiza ausencia de toda fuga.

## Pilotos RTX 3060 720p, objetivo 120 Hz, 2.880 cuadros cada uno
16 cadenas de Blender, fade, presión de payload LVC 823.296 B.
| Parámetro | Cadencia anterior | Cadencia sincronizada |
|---|---:|---:|
| FPS medios observados | 116,329 | 120,001 |
| Peor p99 de ventana ms | 9,170 | 8,803 |
| Máximo ms | 26,625 | 8,993 |
| Intervalos >2x presupuesto | 1 | 0 |
| Swaps/retiros | 82/82 | 82/82 |
| Alloc/free | 226/226 | 226/226 |

Ningún exceso de presupuesto de heaps ni errores de validación detectados.
Los dos cumplen integridad, ninguno cumple todavía p99 estrictamente
<=8,333 ms. Se elige la cadencia sincronizada previa (PLUSD_PHASE_PACING)
como candidata para resistencia, no como ajuste global por defecto.

## Próximas puertas
- 30 minutos sin reinicio: finalizar con todas las bases residentes,
  memoria contabilizada, sin error del driver, cuantificar p99, picos y
  deriva de RAM/heaps. No sustituir por muchos procesos cortos.
- Repetir en 1080p y con escenas completas y VFX/actores dinámicos:
  el campo sintético no certifica la misión ni todas las GPU.
- Puerta 6: misión oficial con entrada, recuperación de unidad, oleadas,
  estado, sonido, salida y persistencia comprobados. Separar prueba
  de reglas de simulación de una ejecución Vulkan del juego real. No
  modificar la copia del usuario ni el progreso en QA.
