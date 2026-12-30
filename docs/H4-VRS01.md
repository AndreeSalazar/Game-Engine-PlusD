# H4-VRS01: VRS nativo por pipeline en reflejo planar

Verde local de capacidad, negociación y ganancia del pase. Amarillo
global: calidad del reflejo en escenas reales, mapa por regiones
y examen C06. No activar por defecto ni promover master.

## Ley
SUPER GRAFO VRS 0.1 (1245f90) registró SDK 1.4.350 y consulta
física VkPhysicalDeviceFragmentShadingRateKHR. RTX3060: 7 pares
de tasa, pipeline/primitive/attachment true, tesela 16x16.
2x2 admite muestras 1/2/4; 4x4 solo 1. Advertised no es enabled.
Se habilita pipelineFragmentShadingRate solo con PLUSD_VRS_PLANAR=1
y enumeración que confirma 2x2 con 1 muestra; ausente/error -> 1x1.
Pipeline planar usa VkPipelineFragmentShadingRateStateCreateInfoKHR
estático 2x2 KEEP/KEEP. No estado dinámico filtrándose a otros pases.
Todo G-buffer, profundidad codificada, movimiento, vidrio, humo,
UI e historial permanecen 1x1. No attachment nuevo ni imágenes
adicionales por diseño, no se midió VRAM total en este hito.
El pase planar colorea su objetivo auxiliar; no habilitarlo en
espejos nítidos sin comprobar. Prueba de laboratorio, no regla global.

## Banco real GPU RTX3060
1080p, sala sintética con plano de agua, humo y luces cambiantes.
144 capturas (36 por corrida A/B/B/A), validación Vulkan/sync
solicitadas. Logs confirman negociación y pipeline VRS activo
solo en B. Sin VUID/errores observados.
A/A y B/B 74,649,584/74,649,600
exactos, max 1 RGB8. A/B 73,505,158/74,649,600
exactos (98.466915%),
max 44 RGB8, MAE medio 0.006900;
diferencia concentrada abajo en reflexión. No equivalencia exacta
de todos los reflejos, revisar visualmente bordes y movimiento real.

## Rendimiento sin captura ni timers y perfil separado
A/B/B/A, IMMEDIATE, 120 calientes +240 intervalos por corrida.
- Planar profile: 0.535575/0.567700 ms -> 0.186425/0.186525 ms.
  Media 0.551638 -> 0.186475 ms, reducción observada 66.196%.
- Measure: 95.64/94.38 -> 98.24/97.63 FPS,
  media 95.010->97.935, +3.079%.
- p95 A 16.763/16.813 ms -> B 16.303/16.387 ms.
  Intervalos mayores de 16.67ms: A total 30, B total 2.
No es certificación 60Hz estrictos ni FPS de todo VOID WORLD,
no deducir 75% de ahorro global. Perfil GPU otros pases varían.
242 pruebas Rust, 1 preexistente ignorada, Clippy, formato,
estructura y Release. Master y arte oficial intactos.

Siguiente: medir VRS sobre regiones de color suave por attachment,
enfoque LV de máscara conservadora. Desarrollar clasificador
de baja frecuencia y bordes/disoclusiones o conservar 1x1.
No aplicar a MRT geométrico. En vidrio, scissor del panel antes
de toda reducción de frecuencia. Registrar pruebas visuales de
escenas reales y fallback en hardware sin VRS.
Reproducción tools/validation/vrs-planar-qa.py EXE FIXTURE SALIDA.
