# Neuronal Web - vision nocturna v0.1

## Contrato de juego

El manifiesto Vulkan `ProjectSettings/Project.json` puede declarar el campo
opcional `"night_vision": true`. Habilita la tecla M, pero comienza desactivado.
Un proyecto anterior o que declare false no recibe el efecto y M no cambia el
estado. Una nueva partida/sesion comienza apagada. La tecla se conmuta una vez
por pulsacion, ignora repeticiones y exige liberacion; perder foco libera la
tecla manteniendo el estado de la visera. Transicion de 0.25 s con el reloj de
simulacion, reversible en cualquier punto. La ventana declara Neuronal Web
M: ON/OFF y el log anuncia cada cambio. No se agrega una interfaz flotante ni
se modifica el HUD narrativo existente.

## Composicion optica

El shader aplica la curva solo al color visible final, despues de exposicion y
curva filmica y antes del overlay de ruta. Aclara sombras sin elevar el negro
exacto ni los brillos a partir de la zona de proteccion (luminancia >=0.48 o
canal pico >=1.0). Moderada desaturacion y tinte frio de baja intensidad,
con compresion por pico para preservar la relacion RGB. Los modos de depuracion
material no aplican el efecto. No cambia iluminacion fisica, sombras, rayos,
geometria, colisiones o visibilidad; **no permite ver a traves de paredes** y
no inventa informacion en zonas con RGB negro exacto.

La transicion viaja en la fraccion [0,0.25] de una palabra de flags enteros
existente en la composicion; los umbrales anteriores de los flags siguen
separados. No se amplia el limite de 128 bytes de push constants ni se agrega
un pase, buffer/textura o relanzamiento de pipelines. El valor cero salta la
curva. El coste GPU y la apariencia final se miden, no se presuponen.

## Diagnostico reproducible

`PLUSD_NIGHT_VISION=0` o `1` fija la condicion **inicial** (1 comienza con
transicion completa). Solo en proyecto opt-in; en legado se ignora. Un valor
no valido en opt-in se rechaza antes de cargar la escena. Sin esta variable la
visera comienza apagada incluso si esta habilitada. No se persiste en el juego
ni se reescribe el manifiesto.

```powershell
$env:PLUSD_NIGHT_VISION='0'
$env:PLUSD_VK_FRAMES='121'
$env:PLUSD_VK_ENTRADA_FIJA='1'
$env:PLUSD_VK_ENCUENTRO='1'
$env:PLUSD_VK_CAPTURA_PNG='C:\capturas\NW-off.png'
.\Runtime\PlusD.exe --project .
$env:PLUSD_NIGHT_VISION='1'
$env:PLUSD_VK_CAPTURA_PNG='C:\capturas\NW-on.png'
.\Runtime\PlusD.exe --project .
```

Los archivos son ejemplos: elegir destino existente/escribible. Comparar misma
version, preset, camara, semilla, reloj, contenido y fotograma. El replay bloquea
entrada real y `PLUSD_VK_ENTRADA_FIJA` conserva la prueba aislada. Al jugar sin
replay y sin ese flag, M cambia manualmente el estado. `--inspect-project`
devuelve `night_vision.available` y `night_vision.active`, sin medir GPU.

## Carril JUG-NW01

- Consume entrada M, delta de tiempo y RGB compuesto; entrega estado diagnostico
  e intensidad optica aplicada a pixels visibles. No es iluminacion universal.
- Dueños: `src/vulkan/night_vision.rs`, Project/Session y bin Vulkan;
  renderer Present/passes y GLSL post/night-vision. La referencia CPU comprueba
  la curva escalar y transicion; GPU debe validar el shader con capturas A/B.
- Pruebas pendientes fuera del carril CPU: GPU Vulkan en hardware, transicion
  de M con teclado real y comparativa visual/tiempos a igualdad de escena.

### Pulsacion sintetica diagnóstica

Exclusivamente con el replay (`PLUSD_VK_ENCUENTRO=1`, `PLUSD_VK_FRAMES`),
`PLUSD_NIGHT_VISION_TOGGLE_FRAME=30` simula press/repeat/release de M en el
fotograma 30 (rango 0..900). Usa la misma funcion de eventos M que el teclado,
registra una sola conmutacion y transicion real con el delta del replay. Dejar
`PLUSD_NIGHT_VISION=0` para arrancar apagado. No equivale a una prueba fisica del
teclado. Eliminar la variable para comparar los dos presets opticos fijos.
La inspeccion devuelve tambien `night_vision.toggle_frame` (null sin flag).
### Evidencia CPU Windows

StructureOnly, formato y Clippy aprobados. ASH 224 pruebas (tres nuevas),
WGPU 149. Recheck de las tres pruebas y Clippy tras el guard de replay
(una pulsacion aunque se reintente el mismo fotograma). Release Vulkan
compilada. Inspeccion CPU del fixture opt-in: default OFF, env 0 OFF,
env 1 ON, toggle_frame 30 con estado inicial OFF; legado ignora env 1;
valor diagnostico "on" invalido retorna 1. Capturas y coste GPU pendientes.
Logs en No incluye/Night-Vision-01.