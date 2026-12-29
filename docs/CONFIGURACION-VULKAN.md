# Configuración Vulkan — presupuesto de presentación v0.1

Un proyecto ash puede declarar `"max_fps": 60` en ProjectSettings/Project.json.
0 (también el valor cuando el campo no existe) conserva la ruta anterior sin tope
aplicado por PlusD. Se admiten enteros 15–240. Para diagnósticos, la variable
PLUSD_MAX_FPS sustituye ese valor; 0 permite medir sin este límite.
PLUSD_VK_FRAMES continúa siendo un límite de cantidad de cuadros, no de frecuencia.

El ejecutable programa el siguiente cuadro desde el instante de inicio del actual.
La ventana espera mediante WaitUntil de winit, conserva el procesamiento de
entrada y vuelve a comprobar el plazo si llegan redibujos del sistema. No añade
una espera artificial si el render sobrepasa el presupuesto. Minimizar suspende
el redibujo programado; resize permite reanudar. No hay cambio de shaders,
calidad, física, resolución ni configuración global del controlador. No es
sincronización adaptativa, no garantiza FPS mínimos, ni sustituye perfiles GPU.

La opción y el valor efectivo aparecen en la inspección o el registro de arranque.
Un límite de cantidad de cuadros registra tiempo de pared, que incluye trabajo
de preparación en el primer cuadro; no representa una medida de cola GPU.
Las ventanas de otros backends y los perfiles sin límite se mantienen.

## Verificación

- Windows; tools/plusd.ps1 -Offline -StructureOnly y -Offline -Backend ash:
  formato, Clippy y 204 pruebas aprobadas (25 renderer, 132 aplicación,
  4 assets, 40 destrucción, 3 física). El build debug ash termina correctamente.
- Control nativo de triángulo a 720p, RTX 3060, Vulkan 1.4.341:
  61 cuadros presentados, 2,023 s con tope 30 (30,15 cuadros/s por conteo)
  y 1,023 s con tope 60 (59,61 cuadros/s). Sin avisos de validación.
- Los proyectos antiguos no cambian salvo si optan por el campo o variable.
  Las pruebas de ventana completa en todos los adaptadores quedan pendientes.
- El perfil de contenido privado mantiene su evidencia fuera del repositorio.

El siguiente corte de optimización debe medirse con temporizadores por pase,
calidad constante y geometría idéntica: no confundir el límite de FPS con
aceleración del render, y no seleccionar perfiles automáticos sin medidas.