# Nieves · sólido FEM 3D, entalla y tracción entre tetraedros

Esta probeta extiende la [viga FEM](NIEVES-VIGA.md) a un volumen que puede contraerse transversalmente y redistribuir esfuerzo alrededor de una entalla. Separa la rotación rígida de la deformación, calcula el tensor de Cauchy en cada tetraedro y permite inspeccionar la sección interior. No abre todavía una grieta.

## Probar con Vulkan nativo

```powershell
.\tools\launchers\nieves\NievesSolido.cmd --solid-notch --solid-cutaway --solid-stress
.\tools\launchers\nieves\NievesSolido.cmd --solid-mode spin --solid-stress
.\tools\launchers\nieves\NievesSolido.cmd --solid-mode compression --solid-mises
```

- **R** aplica o retira la carga de los extremos (o el giro en el modo `spin`). **B** reinicia.
- **F8** alterna la vista del sólido entero y su sección central con aristas de malla. Es sólo un corte de visualización: no borra tetraedros del solver.
- **F9** alterna entre material, tensión principal positiva y von Mises. Ambos mapas usan la misma escala en todos los ensayos: rojo a partir de 450 kPa. Von Mises no tiene signo; la compresión se confirma por la reacción negativa y el menor autovalor, no por el color.
- **F10** imprime la medición y la cara candidata en el terminal. `--solid-mesh coarse|fine|mirrored` cambia el mallado, no la geometría. `--solid-mode rotated-tension` conserva la carga y gira la pieza 137°.
- `--solid-strain 0.06` prescribe un desplazamiento relativo del 6 % de la longitud. Es una prueba de desplazamiento controlado sin gravedad ni dinámica de contacto elástico. El bloqueo del jugador es conservador, por caja.

## Verificar y llevar una captura a Houdini

```powershell
pwsh -NoProfile -File tools/validation/nieves-physics/nieves-solido.ps1
.\tools\launchers\nieves\NievesSolido.cmd --solid-notch --solid-cutaway --solid-stress --solid-frame 72 --capture entalla.png --solid-export entalla.solid.json
python 'Construcción para blender/Python/Utilidades/Houdini/plusd_tetra_sop.py' entalla.solid.json
```

Los dos archivos de captura deben ser nuevos. Cada JSON incluye coordenadas en reposo y actuales, fuerza interna por nodo, índices de tetraedros, tensor de Cauchy, esfuerzos principales, Jacobiano, superficie exterior, sección central y la cara de mayor apertura. Coordenadas en metros, fuerzas en N y tensiones en Pa. No se escriben archivos dentro de Houdini.

Para inspeccionarlo en Houdini, crea un **Python SOP** con un parámetro de texto llamado `snapshot` que apunte al JSON. En el código del nodo, ejecuta este adaptador con la ruta real del repositorio:

```python
import runpy
runpy.run_path(r"C:\ruta\Game Engine PlusD\Construcción para blender\Python\Utilidades\Houdini\plusd_tetra_sop.py")["cook"]()
```

El adaptador crea puntos compartidos y tetraedros nativos, les copia los atributos y agrupa los dos elementos adyacentes a la cara candidata en `opening_candidate_neighbors`. La lectura del JSON se valida con Python sin Houdini; el cook del nodo se basa en [la API de geometría HOM de SideFX](https://www.sidefx.com/docs/houdini/hom/hou/Geometry.html) y no se ejecutó dentro de Houdini en esta prueba.

## Implementación y controles

1. **Cinemática.** Por tetraedro se precalcula la inversa de reposo. En cada pose se forma F y se separa F = R U por iteración polar. El modelo corrotacional usa U − I para la energía elástica y transforma el esfuerzo al espacio actual. Un giro rígido no cambia U ni la energía. Se rechazan configuraciones invertidas; no se usa una reflexión como rotación.
2. **Equilibrio.** Se prescriben las coordenadas X de las placas y se fijan tres grados de libertad laterales para eliminar modos rígidos sin impedir la respuesta de Poisson. Un Cholesky de la rigidez de reposo precondiciona la minimización; la búsqueda de paso descarta inversiones y pasos que aumenten la energía. El informe muestra el residuo de los grados libres en newtons y distingue convergencia de límite de iteraciones.
3. **Campo y candidato.** La tensión se obtiene del tensor de Cauchy P Fᵀ / J, con tres autovalores y dirección de mayor tracción. En caras internas a media luz se promedia el tensor de los dos vecinos y se mide la tracción normal n·σ·n y la cortante. Se informa la cara de mayor apertura, no una ruta de grieta. Usar el mismo rango físico evita confundir la singularidad del agarre con la entalla.
4. **Render.** La piel y la vista seccionada usan los mismos nodos del solver. En la rampa se actualizan posiciones y mapa por un bloque uniforme, no se sube una malla nueva por cuadro. Las normales conservan su orientación de referencia bajo deformación pequeña y se rotan con el giro global. El mapa colorea el máximo por nodo de sus tetraedros incidentes.

| Control | Resultado de referencia |
| --- | --- |
| Cupón liso al ±6 % | **±254.016 N** de reacción nominal y **824,376 / 855,624 mm** de altura bajo tracción/compresión, iguales al modelo analítico. |
| Giro rígido de 137° | Tensión de von Mises por debajo de **10⁻⁷ Pa**. Con carga y giro, se preservan energía, reacción axial y magnitudes principales; cambia su dirección. |
| Entalla al 6 % | **682,7 kPa** de pico principal frente a **373,8 kPa** en liso. La malla gruesa da **661,7 kPa**, y al invertir diagonales la zona de mayor esfuerzo sigue junto a la entalla. |
| Cubo independiente, 12 tetraedros y nodo central libre | Con 1 % de deformación y contracción de Poisson: **±10 kN** de reacción y **50 J**. Al girarlo 37°, se rotan las fuerzas nodales sin cambiar la energía. |

En la entalla, la cara con mayor apertura recibió **520,5 kPa** (tracción normal) en **0,08385 m²**. En la prueba de 300 cuadros de la RTX 3060 a **1600 × 900**, el p95 fue **12,00 ms**; el mayor paso CPU de la probeta, con equilibrio y evaluación del campo, fue **0,572 ms**. No es una medición de un escenario completo.

El paso posterior es abrir una junta de prueba con ley cohesiva calibrada (tracción, energía de fractura y descarga) y medir la propagación frente al refinamiento de malla. El máximo actual de una entalla aguda **no** es un dato material convergido; comparar dos mallados comprueba persistencia de la zona, no certifica una ruta geométrica de grieta. No incluye plasticidad, contacto deformable, remallado ni generación de escombros.

Referencias: [Parker y O’Brien, *Real-Time Deformation and Fracture in a Game Environment*](https://graphics.berkeley.edu/papers/Parker-RTD-2009-08/Parker-RTD-2009-08.pdf), [Cornell, *Physically Based Animation*, apuntes sobre FEM corrotacional](https://www.cs.cornell.edu/courses/cs5643/2010sp/), y [bibliografía de PlusD](FISICA-PRO-REFERENCIAS.md).
