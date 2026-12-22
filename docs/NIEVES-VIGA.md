# Nieves · flexión, vibración y rotura de una viga

Este laboratorio complementa al [muro de juntas discretas](NIEVES-ESTRUCTURA.md). El muro ya sabe qué conexión pierde capacidad. La viga añade otra pregunta: cuánto se deforma un elemento intacto, cómo vibra al descargarlo y en qué sección cede si se excede su resistencia.

## Probarlo en Vulkan nativo

```powershell
# Flexión elástica
.\tools\launchers\nieves\NievesViga.cmd --beam-stress

# Daño acumulado y liberación de un tramo con colisión 3D
.\tools\launchers\nieves\NievesViga.cmd --beam-force 3600 --beam-stress

# Retirar de golpe la carga y ver la vibración amortiguada
.\tools\launchers\nieves\NievesViga.cmd --beam-pulse --beam-stress
```

**R** inicia la rampa de carga o descarga. En la prueba de pulso, se retira automáticamente a los 160 ticks (1,33 s) después de iniciarla. **B** reinicia si el jugador no está encima de la viga. **F9** alterna el mapa de tensión y la regla visual de la punta: cada marca pequeña son 5 cm y la marca cian es la posición de equilibrio bajo peso propio. El color va de cian (baja utilización) a amarillo (cerca del límite) y rojo (sobrecarga). El mapa pinta la relación entre esfuerzo y resistencia de cada sección, no temperatura.

Controles opcionales:

- `--beam-point 0.55`: aplica la fuerza puntual al 55 % de la luz. No requiere coincidir con un nodo.
- `--beam-spread 680 --beam-force 0`: aplica 680 N/m adicionales, distribuidos sobre la luz, más el propio peso.
- `--beam-material timber|stone|steel`: tres perfiles ficticios de juego; cambia rigidez, densidad y umbral. `--beam-uniform-material` elimina la sección debilitada de prueba.
- `--beam-dynamic`: dinámica con inercia aun sin activar la descarga instantánea de `--beam-pulse`.
- `--beam-frame 90 --capture una-captura.png`: imagen sin avance de tiempo real, exactamente en el tick 180. El archivo de captura debe ser nuevo.

## Implementación matemática

**Flexión.** Viga Euler–Bernoulli, con 12 elementos cúbicos de Hermite en Nieves (el solver admite 1–64). Cada nodo tiene desplazamiento transversal y pendiente. Los dos del empotramiento se fijan a cero. La matriz de rigidez usa el producto EI, con I = ancho × altura³ / 12. La carga puntual se reparte mediante las funciones de forma; la repartida usa su vector nodal consistente. Se factoriza una matriz simétrica de banda en f64 una vez por probeta. El sistema estático no se vuelve a resolver si la carga no cambia.

**Vibración.** Matriz de masa consistente y amortiguación proporcional a la masa. La integración Newmark de aceleración media (β = 1/4, γ = 1/2) marcha a 120 Hz. Una descarga instantánea actualiza la aceleración sin saltar la posición ni la velocidad. Se mide la frecuencia con cruces interpolados de la punta respecto del equilibrio bajo peso propio.

**Daño.** La curvatura de los elementos produce el esfuerzo longitudinal de flexión en la fibra extrema. La sección acumula daño sólo si supera el umbral. Descargarla no borra el daño; no hay plasticidad ni reducción progresiva de rigidez antes de la separación. El caso de prueba debilita la resistencia de la sección a 0,8 m sin alterar su rigidez elástica. Al ceder, la parte libre pasa a un cuerpo rígido 3D con volumen conservado y pose aproximada por su cuerda. En dinámica se transfieren velocidades lineal y angular estimadas de sus extremos. Se conserva la colisión al dormir, con el mismo sólido que se dibuja para el tramo rígido.

**Render.** La viga conserva su malla en GPU durante la flexión. Cambian las poses por nodo, las normales y el mapa de tensión mediante el bloque uniforme ya existente. Sólo se sustituye la geometría al reconstruir o romper; el mapa no lee resultados de vuelta desde GPU. La parte intacta usa cajas por segmento para bloquear al jugador; la parte desprendida choca con suelo, pedestal y jugador con el solver rígido.

## Cómo sabemos si está bien

```powershell
pwsh -NoProfile -File tools/validation/nieves-physics/nieves-viga.ps1
```

| Caso | Qué exige la prueba |
| --- | --- |
| Peso propio, punta, carga entre nodos y carga repartida | La flecha y las reacciones encajan con la solución cerrada del mismo modelo. La prueba analítica de punta también compara posiciones entre nodos. |
| Sobrecarga | Con 3.600 N, se acumula daño sin perder geometría de golpe y cede primero la sección debilitada. El tramo se apoya en el suelo, duerme y repite su pose con el mismo ensayo fijo. |
| Vibración sin rotura | La punta cruza el equilibrio varias veces después de retirar la carga; la frecuencia medida queda a menos del 1,5 % de la referencia. El test unitario adicional verifica conservación de energía sin fuerza ni amortiguación. |
| Integración | Capturas con validación de Vulkan y sincronización; sesión de cámara fija de 300 cuadros por el launcher nativo, sin capas de validación en la medición de rendimiento. |

Cifras de referencia: **43,04 mm** de flecha por peso propio y **191,41 mm** con 1.800 N en la punta más peso propio. La sección de prueba cedió a los **104 ticks (0,867 s)** con 3.600 N. En la descarga, la medición dio **2,978 Hz** frente a **2,987 Hz** de referencia. La coincidencia verifica el cálculo para este modelo; no certifica la resistencia de un material real. En una pasada en la RTX 3060 a 1600 × 900, el p95 de la sesión dinámica fue 13,40 ms y el peor cuadro 14,30 ms. El paso de cálculo de la viga alcanzó un máximo de 11,3 µs CPU, excluyendo renderizado y contacto rígido.

## Lo siguiente

La [probeta 3D de tetraedros](NIEVES-SOLIDO.md) ya incorpora los ensayos de tracción, compresión y giro rígido sin esfuerzo interno. Antes de introducir grietas volumétricas, compara la concentración en una entalla al cambiar la malla. Luego conectar esa rotura con materiales mixtos. La viga actual no resuelve torsión, deformación por corte, grandes rotaciones en la fase elástica, ni trayectorias arbitrarias de grietas dentro de sólidos. La sección de ruptura de la demo es discreta; el tramo separado se aproxima como un prisma convexo rígido.

Referencias de implementación: [TU Delft, elementos Euler–Bernoulli](https://teachbooks.tudelft.nl/computational-modelling/structural_linear/euler_bernouilli.html), [TU Delft, FEM dinámico de una viga](https://teachbooks.tudelft.nl/computational-modelling/dynamics/Exercises/str_elem_dyn_workshops/Workshop_FEM_dyn_beam.html), y [bibliografía de física de PlusD](FISICA-PRO-REFERENCIAS.md).
