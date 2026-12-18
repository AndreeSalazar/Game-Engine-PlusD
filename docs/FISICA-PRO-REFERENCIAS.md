# Física de destrucción para PlusD: referencias y decisiones

Alcance: un muro de materiales distintos que se rompa con un golpe,
se simule con colisiones, y se pueda recorrer en Vulkan. Esto es una
síntesis de documentación y fuentes públicas, no una reconstrucción
del código interno de Houdini ni un catálogo de todos sus solvers.

## Houdini: qué estudiar primero y qué no copiar literalmente

1. [Voronoi Fracture](https://www.sidefx.com/docs/houdini/nodes/sop/voronoifracture.html)
   recibe la malla y los puntos generadores. Distingue exterior e
   interior, y puede identificar la pieza vecina de una cara de corte.
   En PlusD eso se traduce en fragmentos cerrados, pares de caras
   interiores y puntos cerca del impacto, no en una textura de grietas.
2. [RBD Material Fracture](https://www.sidefx.com/docs/houdini/nodes/sop/rbdmaterialfracture.html)
   separa materiales y etapas: fractura primaria, detalle/desconchado,
   geometría de colisión y restricciones. No hay una sola distribución
   de Voronoi que reproduzca madera, vidrio, piedra y metal. Para PlusD:
   estirar celdas en la dirección de la veta en madera, usar tamaños
   distintos cerca del golpe y conservar un perfil independiente de
   densidad, resistencia y acabado de cada material.
3. [Tutorial oficial de un muro compuesto](https://www.sidefx.com/docs/houdini/destruction/tutorials/intro_to_mbd_2.html):
   piezas por material, base anclada, uniones internas y entre
   materiales, y separación entre representación de alta resolución y
   proxies. El aprendizaje más valioso es que **dónde se corta** y
   **cuándo se suelta** son dos decisiones separadas. La fuerza que
   rompe una unión no tiene por qué fracturar también la pieza.
4. [Restricciones RBD](https://www.sidefx.com/docs/houdini/destruction/constraints.html)
   y [simulación RBD en SOP](https://www.sidefx.com/docs/houdini/destruction/sop_sim.html):
   el grafo de restricciones, el solver y los proxies son datos
   distintos. En PlusD, la siguiente extensión es guardar área,
   ancla y tipo por enlace; después de romper enlaces, propagar
   conectividad con la base y liberar solo las islas sin apoyo.
   No tomar valores arbitrarios de una interfaz como pascales o julios.

### Video de referencia

[SideFX, RBD Tools Update (masterclass de Cameron White)](https://www.sidefx.com/tutorials/h17-masterclass-rbd-tools-update/).
La versión del video es histórica; contrastar los detalles de los nodos
con el manual actual, no con nombres exactos de parámetros del video.

| Tiempo del índice oficial | Qué buscar | Decisión para PlusD |
| --- | --- | --- |
| [00:35](https://www.youtube.com/watch?v=lG0iZCv-sPQ&t=35s) | Restricciones, uniones rígidas y blandas | Separar pérdida de apoyo de fractura de malla. |
| [20:29](https://www.youtube.com/watch?v=lG0iZCv-sPQ&t=1229s) | Descomposición convexa | Usar proxies convexos y medir el costo de aumentar su detalle. |
| 33:37 / 36:59 | Centroides y transformación de piezas | Tratar centro de masa, pivote de render y rotación por separado. |
| [43:08](https://www.youtube.com/watch?v=lG0iZCv-sPQ&t=2588s) | Fractura Voronoi | Sembrar puntos en XYZ y validar cada corte. |
| 1:12:25 | Fractura booleana | Posponer mallas arbitrarias/cóncavas hasta tener un kernel robusto. |
| [1:42:29](https://www.youtube.com/watch?v=lG0iZCv-sPQ&t=6149s) | Fractura por material | Probar el mismo golpe y distinguir el patrón y la respuesta. |

Además del índice y la guía escrita, contrasté dos tramos visuales:

- [43:09, Voronoi](https://player.vimeo.com/video/332035825#t=43m09s):
  se ve la rama independiente de puntos dispersos que entra al nodo,
  las opciones para crear caras interiores y ajustar sus normales, y
  los grupos de interior y exterior en la tabla. En PlusD el recorte
  guarda caras interiores por separado; las caras exteriores retienen
  su material, no se repintan como corte.
- [1:43:37, materiales](https://player.vimeo.com/video/332035825#t=1h43m37s):
  aparecen tres ventanas con trazados radiales de orígenes distintos y
  guías elongadas en madera. Se ven nodos para vidrio, madera y concreto,
  y controles de dirección, separación y desplazamiento de la veta.
  En PlusD la madera usa métricas distintas según el eje; los patrones
  de vidrio y su red de uniones siguen pendientes.

No revisé íntegramente las casi dos horas ni verifiqué el audio o
subtítulos. Los tiempos restantes son del índice publicado. Los PNG y
la telemetría de Nieves sí provienen de corridas reales del motor.

## Matemática que sí afecta el resultado

### 1. Geometría: de puntos a celdas cerradas

Una celda contiene los puntos más cercanos a su semilla que a las
demás. Con una métrica de material diagonal positiva M, el límite
contra la semilla j es el semiespacio:

```text
2 (sⱼ − sᵢ)ᵀ M x ≤ sⱼᵀ M sⱼ − sᵢᵀ M sᵢ
```

Se corta el sólido convexo contra esos planos, se cierran las tapas
opuestas, se comprueba que los pares coincidan y se rechazan celdas muy
pequeñas. Para vetas, ponderar distinto las distancias según el eje;
no desplazar caprichosamente las caras compartidas después del corte,
porque abriría grietas numéricas. Las pruebas deben comprobar semillas
no coplanares, caras con componente Z, soldadura de aristas y volumen
comparado con el padre (error relativo ≤0,1% en este caso de prueba).

Para operaciones geométricas sensibles: [Shewchuk, predicados robustos
de orientación](https://www.cs.cmu.edu/~quake/robust.html). Prioridad
cuando haya casos casi coplanares, cortes acumulados o mallas mayores;
no implica que el motor ya use predicados adaptativos exactos.

### 2. Masa y giro

Con densidad uniforme, masa = densidad × volumen. Un tetraedro con
vértices locales a, b, c y el origen aporta volumen firmado
`dot(a, cross(b, c))/6`. La suma sobre la superficie orientada permite
integrar momentos y calcular centro de masa e inercia. La inercia de
una pieza tiene sentido alrededor de su centro de masa; en mundo se
transforma con la rotación. Un impacto lejos de ese centro añade
momento angular mediante el brazo del contacto, no con un giro
dibujado a mano. El pivote del modelo se reconstruye a partir de la
pose física. Al partir una pieza que ya se mueve, los hijos heredan
su pose y la velocidad del punto donde estaban.

Leer [Mirtich, Fast and Accurate Computation of Polyhedral Mass Properties](https://people.eecs.berkeley.edu/~jfc/mirtich/massProps.html)
y [Baraff, notas de SIGGRAPH sobre dinámica rígida](https://www.cs.cmu.edu/~baraff/sigcourse/).
Pruebas: masa y centro de un prisma simple contra fórmula analítica;
conservación de volumen; rotación por un golpe fuera del centro;
norma del cuaternión cerca de uno.

### 3. Contacto, fricción y estabilidad

Separar fase amplia (cajas) y estrecha (convexos). Para SAT en 3D se
proyectan sobre normales de caras y productos cruzados entre aristas.
Un eje separador descarta la colisión. Para responder se calcula la
velocidad relativa en el punto (traslación + giro), se aplica impulso
normal y se limita la fricción tangencial en función de la carga
normal. Usar iteraciones y un paso fijo para que dos repeticiones no
dependan de la tasa de refresco. La restitución debe distinguir un
choque de un contacto lento en reposo.

Fuentes: [Ericson, Real-Time Collision Detection](https://shop.elsevier.com/books/real-time-collision-detection/ericson/978-1-55860-732-3)
(capítulos 4–5 y 11: cotas, SAT, barridos y robustez);
[Catto, Modeling and Solving Constraints, GDC 2009](https://box2d.org/files/ErinCatto_ModelingAndSolvingConstraints_GDC2009.pdf)
(impulsos, acumulación y restricciones; sus ejemplos en 2D no son
una implementación 3D para copiar). Complemento: [Millington, Game
Physics Engine Development](https://shop.elsevier.com/books/game-physics-engine-development/millington/978-0-12-381976-5)
para recorrer integración, contactos y pruebas en un motor completo.

### 4. Qué estudiar después, sin venderlo como implementado

| Tema | Fuente primaria | Prueba antes de escalar |
| --- | --- | --- |
| Fractura gobernada por esfuerzos internos, no solo semillas | [O'Brien y Hodgins, fractura frágil](https://graphics.berkeley.edu/papers/Obrien-GMA-1999-08/Obrien-GMA-1999-08.pdf); [Smith, Witkin y Baraff, objetos rompibles por restricciones](https://graphics.cs.cmu.edu/?p=709); [Parker y O'Brien, FEM corrotacional en The Force Unleashed](https://graphics.berkeley.edu/papers/Parker-RTD-2009-08/Parker-RTD-2009-08.pdf) | Una viga no rompe bajo carga subcrítica; cambia el inicio al cambiar la carga; medir partición, hilos y transferencia al render antes de llevar FEM a un nivel entero. |
| Uniones que ceden, deformables y blandos | [Macklin, Müller y Chentanez, XPBD](https://mmacklin.com/xpbd.pdf) | Cambiar paso e iteraciones no altera de forma arbitraria la rigidez nominal. No sustituir el solver rígido solo para agregar una unión. |
| Velocidades altas y mallas delgadas | Ericson, §5.5, y [Gilbert, Johnson y Keerthi: distancia entre convexos](https://doi.org/10.1109/56.2083); investigar avance conservador cuando los pasos discretos fallen | Una astilla rápida no atraviesa un muro fino; medir tiempo de impacto, no solo aumentar el número de pasos. |
| Nieve y polvo | [SideFX Debris Source](https://www.sidefx.com/docs/houdini/nodes/sop/debrissource.html): emitir desde las superficies interiores que acaban de separarse; distinguir marcas, escombros y efectos Vulkan | Un efecto visual no cambia el colisionador. Medir memoria y p95/p99 por cada ruta antes de simular nieve volumétrica. |

## Orden de trabajo y condiciones de salida

- Primero un sólido, luego un apilamiento, un paño mixto y solo al final
  varios muros simultáneos. Guardar malla, material, semilla y punto
  de impacto para poder producir el mismo caso de fallo.
- Invariantes: mallas cerradas y convexas, cuerpos que no quedan bajo el
  suelo, energía que no crece durante el reposo, colisiones que siguen
  al cambiar orientación, y piezas que reanudan movimiento si pierden
  apoyo o reciben un impulso.
- Para calidad visual usar el mismo cuadro con y sin una capa, no
  comparar semillas distintas. Para rendimiento, guardar fase, GPU,
  resolución, p95, peor cuadro y cuadro del impacto. En 60 FPS son
  16,67 ms por cuadro. Un muro que cumple no demuestra un mapa entero.
