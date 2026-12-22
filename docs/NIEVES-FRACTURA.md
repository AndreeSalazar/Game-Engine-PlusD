# Destrucción procedural: laboratorio de Nieves

El crate `crates/plusd-destruction` no depende de Vulkan, assets, Houdini
ni del ejecutable del juego. Toma como inspiración la separación entre
piezas, restricciones y proxies de colisión del
[flujo RBD de SideFX](https://www.sidefx.com/docs/houdini/dyno/fracturing.html).
El sistema de PlusD genera un kit modular propio; no importa nodos,
formatos ni el solver de Houdini.

## Qué se puede probar

La [Regla de Ojos](REGLA-DE-OJOS.md) filtra las caras de este taller
en la GPU. **F8** prueba el detalle visible bajo la linterna; ni ocultar
una cara ni iluminarla cambia su colisión. **P** empuja utilería suelta
sin daño; **R** rompe uniones. Véase [Interacciones y materiales](INTERACCIONES-Y-MATERIALES.md).

```powershell
.\tools\launchers\nieves\NievesVulkanFractura.cmd
# Aumenta candidatos GPU de la nevada, sin cambiar el solver:
.\tools\launchers\nieves\NievesVulkanFractura.cmd --snow-load 4
# Prueba reproducible, con capturas y métricas:
pwsh -NoProfile -File .\tools\validation\nieves-physics\nieves-fracture.ps1
```

- Desde el Refugio, camina en diagonal hacia la derecha del marco, hasta
  el taller procedural. **R** aplica esfuerzo de prueba a la pieza que
  miras; **B** reconstruye el taller activo si no estás ocupando un bloque.
- **E** conserva el cruce a Torre. El segundo taller está a la izquierda
  del sendero desde la llegada. Se construye al acercarse y tiene una
  semilla distinta. Al alejarte se retira su malla; cuando vuelves se
  reutiliza el estado que quedó en memoria.
- **F7** recorre pronósticos sembrados con distintos inicios, duración y
  posibilidad de un segundo frente. `--forecast N` los reproduce; el
  pronóstico cero conserva el perfil de referencia. El lanzador elige e
  imprime un pronóstico distinto al iniciar si no especificas uno. No se
  sortea clima al azar cada fotograma.
- **x4** multiplica por cuatro los candidatos de copos cerca del jugador;
  no convierte 4× candidatos en 4× tiempo ni cambia el relieve. Es una
  opción de estrés, no un ajuste obligatorio de calidad.

## Contrato de este corte

| Parte | Implementado | Fuera de este corte |
| --- | --- | --- |
| Generación | 48 piezas, hiladas alternadas, techo modular y tres props; dimensiones y tonos por semilla | Interiores elaborados, importación GLB genérica, booleans o Voronoi sobre cualquier malla |
| Fractura | Grafo por contacto entre piezas. Romper enlaces y apoyos libera componentes sin soporte | Fractura de material dúctil, subdivisión de escombros o colapso de toda una ciudad |
| Física | Paso fijo 120 Hz, gravedad, disipación; colisiones de cajas barridas por eje entre piezas y contra suelo/jugador. Cámara bloqueada por escombros de altura suficiente | Rotación de sólidos, física convexa, CCD angular, caminar sobre techos o fuerzas calibradas al mundo real |
| Streaming | Dos talleres perezosos, uno por sector; histéresis de 17/26 m y estado de rotura en RAM | Guardado en disco, simulación del Atlas entero, trabajos de generación masiva en paralelo |
| Render | Una malla estática por taller y hasta 64 traslaciones en el uniforme. Mismas poses en escena y sombras; los fragmentos móviles no usan historial estático | Solver de destrucción en GPU, instancias masivas y LOD por edificio |
| Clima | Pronósticos deterministas y estrés GPU de copos reproducible. `--cycles` conserva el benchmark antiguo | Meteorología física, derrumbes por carga de nieve o modificación del heightfield |

Las cajas son deliberadas: el mismo volumen que se dibuja es el volumen
de choque, salvo una junta visual estrecha. El laboratorio prueba que la
cámara se detiene ante una pared intacta, que los escombros generan
contactos y que después puede cruzar la apertura. Es una base para
añadir más recetas, no una promesa de destrucción total de los GLB
existentes. El siguiente salto es admitir **fragmentos convexos con
rotación** y guardar estados por página, midiendo colisión y sombras
por separado.

## Resultado medido

En la RTX 3060 a 1600×900, con validación Vulkan, el mismo recorrido
de 562 cuadros generó un taller de **47 piezas**. La prueba rompió
**51 enlaces**, soltó **17 piezas**, registró **3005 contactos** y la
cámara pasó del lado exterior al interior sin pasar por un sólido. El
p95 entre presentaciones fue **13,74 ms** con carga de nieve x1 y
**13,73 ms** con x4. El promedio GPU de composición más historial,
incluida la pasada de copos, fue **1,75 → 1,82 ms**. En estas dos
corridas no se saturó la presentación; no son cuatro veces el coste
ni una estimación para una ciudad. Son pruebas de la misma demolición
y del mismo clima congelado, no de diferentes pronósticos.

Capturas y registros locales:
`No incluye/Evidencia/Nieves-ash/2026-12-18/fractura-procedural/`.
