# Nieves · carga y derrumbe estructural

Este laboratorio separa tres cosas: fracturar la geometría, decidir qué juntas pierden su capacidad, y resolver la colisión de lo que se desprende. Es una prueba de física para videojuegos sobre la versión de Vulkan nativo, no un cálculo estructural certificado.

## Uso

```powershell
.\tools\launchers\nieves\NievesEstructura.cmd --fracture-seed 21
```

- Mirar la mitad izquierda del muro y pulsar **R** para extraer el apoyo más cercano. El apoyo sale como cuerpo físico; los bloques que carga no reciben una patada del comando. **B** reconstruye, **P** empuja escombros sueltos y **F9** muestra el mapa de juntas.
- Cian: hasta el 68 % de capacidad. Amarillo: más del 68 %, hasta el límite. Rojo: sobrecarga. El grosor representa uso relativo, no fuerza absoluta. Las líneas son un dibujo de diagnóstico en el plano frontal, no grietas ni colisionadores. Se actualizan al recalcular la topología y no se dibujan en el modo normal.
- La misma semilla y el mismo punto se pueden repetir. `--fracture-material stone|wood|brick` cambia la pieza y su perfil. `--structural-stress <Pa>` fija la escala de la prueba, sin margen de arranque automático. Los materiales más ligeros o las juntas de mayor capacidad pueden aguantar. Sin el parámetro, el modo demo sube la capacidad solo si la junta inicial más exigida pasa del 90 %. No se vuelve a calibrar después de una rotura.

Prueba independiente, sin extraer ningún apoyo:

```powershell
.\tools\launchers\nieves\NievesEstructura.cmd --fracture-seed 21 --structural-pressure 7500
```

**R** aplica una presión vertical de prueba a la superficie superior, repartida por el área horizontal proyectada de las caras exteriores. No es masa añadida a los escombros, no incluye una fuerza de impacto y deja de actuar sobre un bloque que se desprende. **B** retira la carga al reconstruir. No se recalibra la resistencia cuando se pulsa **R**.

Capturar el mismo muro a 60 imágenes por segundo, con dos ticks de física por imagen:

```powershell
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -Collapse -Structural -StructuralOverlay -Seed 21 -Hit left -First 0 -Last 48 -Step 4 -NoParticles -ValidateVulkan
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -Collapse -Structural -StructuralControl -Seed 21 -Hit left -First 180 -Last 180 -NoParticles
```

El modo normal de impacto con **corte XYZ** se conserva en `.\tools\launchers\nieves\NievesFisica3D.cmd`. En el laboratorio estructural, **R** es un ensayo de extracción, no el cortador Voronoi.

## Qué calcula

1. **Área real de junta.** El importador cruza los polígonos coplanares de corte con normales opuestas. Proyecta a dos dimensiones, recorta el polígono de intersección y mide su área; una caja que se toca sin cara común no transmite carga.
2. **Peso y transmisión.** Por pieza unida, `w_i = ρ_i V_i g`. Cada eje de junta aporta `k_e = E_efectivo · A_e · factor_junta / L_e` a una matriz laplaciana ponderada. La incógnita es un único desplazamiento virtual vertical por pieza. Los apoyos fijan ese desplazamiento a cero. Se resuelve `K u = w` con Cholesky en f64 y se comprueba el equilibrio `Σ reacción ≈ Σ peso + Σ carga exterior`. El vector no mueve el modelo en pantalla: sirve para calcular `f_e = k_e (u_a - u_b)`.
3. **Daño y cascada.** Compara `|f_e|` con `σ_base · A_e · factor_junta`. Por encima del límite crece el daño a 120 Hz. Como máximo rompe una junta por tick y vuelve a resolver antes de considerar la siguiente. Guarda área, demanda firmada, capacidad, daño y cada evento de fallo por ID. Las juntas laterales tienen parámetros distintos de las que cargan de frente. No se hace un solve en cada cuadro ni hay lectura de vuelta desde la GPU.
4. **Colisión y persistencia durante la sesión.** Cuando un componente pierde todos sus caminos a los apoyos, la carga deja de pasar por él y las piezas pasan al solver rígido 3D en sus poses actuales. Las juntas de un componente desprendido ya no se conservan. Los colisionadores quedan tras dormir; el jugador sigue teniendo que pasar por el hueco o rodear los escombros.

`structural_active_tick_max_ms` mide la mayor duración CPU de un tick activo con redistribución pendiente; incluye cuerpos rígidos si coinciden en ese tick. No es tiempo de GPU ni duración de cuadro. El mapa de diagnóstico se deja apagado en la medición de recorrido.

## Prueba de referencia

```powershell
pwsh -NoProfile -File tools/validation/nieves-physics/nieves-estructura.ps1
```

En la semilla 21, el control de ladrillo se mantiene con 47 juntas y 56,15 kN de reacción. Al extraer el apoyo izquierdo, la primera falla secundaria aparece a los 14 ticks (117 ms); al tick 36 (300 ms) ya fallaron cinco juntas y cayeron seis piezas, además del apoyo extraído. La piedra tuvo seis fallos secundarios; en madera no falló ninguna junta más con la configuración de referencia.

En el ensayo de presión, 1 kPa añadió 2,16 kN y el muro aguantó. Con 7,5 kPa se añadieron 16,2 kN al comenzar, fallaron seis juntas y se soltaron seis piezas sin retirar ningún apoyo. El ensayo inspecciona presión ligera y pesada, además de pérdida de apoyo.

En la RTX 3060 a 1600 × 900, el recorrido rodeó los escombros sin quitar colisionadores: 13,39–13,41 ms de p95 en dos pasadas, 15,61–26,48 ms de peor cuadro por pasada y 0,26–0,28 ms en el tick CPU activo más costoso. Es una medición del recorrido de referencia, no un objetivo garantizado para cualquier muro. El script comprueba también repetición de poses y capas de validación de Vulkan.

## Límites y siguiente ensayo

El modelo aún no resuelve flexión, deformación continua, grietas a través del volumen por tensión interna, ni fuerzas de un escombro que realimenten las juntas intactas. Usa gravedad, presión vertical de prueba, juntas discretas y parámetros de escena, no tablas de resistencia de ingeniería. La [viga FEM de Nieves](NIEVES-VIGA.md) añade ese ensayo de flexión y vibración en un modo independiente, todavía no en edificios completos.

Referencias: [Bullo, *Lectures on Network Systems*, red de resortes y matriz de rigidez](https://www.control.eng.osaka-cu.ac.jp/teaching/mas2024/Bullo_LecturesNetworkSystems.pdf#page=99), [SideFX, restricciones entre cuerpos rígidos](https://www.sidefx.com/docs/houdini/destruction/constraints.html) y [bibliografía de física de PlusD](FISICA-PRO-REFERENCIAS.md). Es una implementación propia, no una reproducción de las entrañas de Houdini.
