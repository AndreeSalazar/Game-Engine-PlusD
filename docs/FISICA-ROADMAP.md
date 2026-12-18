# Física de PlusD: áreas maestras y siguiente hito en Nieves

La meta no es mantener todos los escombros activos. Es que el mundo cambie de forma creíble, recuerde el cambio y solo simule lo que puede afectar a la escena o al jugador.

## Áreas maestras

| Área | Subcategorías | Estado y prueba que sigue |
| --- | --- | --- |
| Contacto e interacción | Empuje, colisión, capas, gravedad, fricción, impacto | El taller ya separa empuje de rotura. Verificar que un resto quieto bloquee el paso cuando deba y no estorbe si es decorativo. |
| Rígidos y estructuras | Masa, inercia, juntas, apoyos, derrumbe, reposo y reactivación | Hay [rígidos 3D](NIEVES-FISICA3D.md) y [fallo de juntas](NIEVES-ESTRUCTURA.md). Medir qué cuerpos siguen activos y qué reacciona al perder apoyo. |
| Materiales, deformación y fractura | Elasticidad, tensión, compresión, daño, grietas, interior de corte | La [viga](NIEVES-VIGA.md) y el [sólido 3D](NIEVES-SOLIDO.md) son ensayos distintos. El sólido detecta una cara candidata; no propaga grietas. |
| Persistencia y nivel de simulación | Identidades, cambios por sector, pose final, proxies, reactivación | Siguiente prioridad. El reposo existe dentro de la simulación; no equivale a guardar y reconstruir la ruina al salir del sector. |
| Superficies y medios | Nieve, huellas, barro, agua, polvo y partículas | Separar primero el estado físico que afecta al juego del efecto de GPU. Depositar nieve visual no significa que cambie la colisión del terreno. |
| Flexibles y acoplamiento | Cuerdas, telas, blandos, viento y contacto entre sistemas | Línea futura independiente. No añadirla al hito de escombros. Probar una cuerda o tela con un objetivo de juego antes de ampliarla. |
| Herramientas y verificación | Semillas, captura por cuadro, pausa, exportación, replay y presupuesto | Registrar tiempos CPU/GPU por separado, memoria y cuerpos activos; decidir cómo reproducir una regresión sin mirar solo capturas. |

Un material visual no decide por sí solo si un objeto colisiona. El perfil físico describe su respuesta; el rol de juego determina quién puede tocarlo y si puede volver a moverse. El render no decide ninguno de los dos.

## Hito 1: ruina híbrida persistente

Implementadas [activación por proximidad](NIEVES-PROXIMIDAD.md) y [persistencia del muro en disco](NIEVES-RUINAS-GUARDADO.md). Nieves ya prueba [restos fijos, reactivables y visuales](NIEVES-ROLES-RESTOS.md).

Hay tres decisiones independientes: qué se guarda, qué colisiona y qué se integra. Pueden coexistir en el mismo derrumbe:

| Estado | Paso físico | Colisión |
| --- | --- | --- |
| Dinámico | Sí, mientras tenga movimiento significativo. | Según sus capas: mundo, jugador u otros cuerpos. |
| Dormido y reactivable | No se integra mientras está estable; puede despertar por un impacto válido, empuje o pérdida de apoyo. | Conserva un proxy que permite bloquear o detectar la interacción pertinente. |
| Estático definitivo | No se integra ni despierta. | Solo un proxy fijo si afecta el paso, sirve de apoyo o debe recibir consultas. |
| Visual | No participa en la física de juego. Puede tener un efecto visual breve. | Ninguna. Astillas pequeñas, polvo y detalle superficial son candidatos, no reglas por tamaño. |

Ejemplo: al caer una pared, un bloque grande queda cruzado en la puerta y bloquea al jugador aunque esté quieto. Una tabla que se puede empujar queda dormida hasta tocarla con fuerza suficiente. El cascajo decorativo queda dibujado, sin collider. El polvo se disipa y no se guarda. Un aparente cascajo pequeño que sujete una tabla no se degrada a visual mientras esa dependencia siga vigente.

### Qué recordar y cuándo dejar de trabajar

- Guardar cambios respecto al sector intacto: ID estable del objeto, estado de rotura, variante/semilla y versión de receta, IDs y poses finales de restos persistentes y política de colisión. Recuperar las poses guardadas; no volver a simular la caída ni confiar en que la semilla reproduzca la misma pose tras cambiar el solver.
- En sector descargado no hay pasos ni colliders residentes. Al recargar, instalar los proxies necesarios antes de que el jugador pueda entrar. Si se permite salir mientras un cuerpo sigue en movimiento, no promoverlo silenciosamente a estático: guardar pose y velocidades para retomar o retenerlo activo hasta un punto seguro, según el modo.
- Promover solo después de estabilidad y apoyo. El caso que puede reactivarse sigue dormido, no estático definitivo. La distancia a la cámara o estar fuera de cuadro no basta para quitar colisión; la **Regla de Ojos** solo decide qué dibujar.
- Separar proxy del dibujo: un bloque no necesita la malla detallada de la fractura para bloquear el paso. Medir el costo de consultas y memoria además del tiempo de integración. Con los fragmentos quietos no se exige cero trabajo global de física: el jugador aún puede consultar sus proxies.

### Cierre comprobable en Nieves

1. Derribar una escena fija con un bloque que tapa el paso, una pieza reactivable y restos decorativos. Tras el reposo, los restos quietos no se integran. El bloque bloquea, la tabla despierta por contacto válido y el detalle visual no registra candidatos de colisión.
2. Descargar y volver a cargar el sector; luego cerrar y cargar la partida. El muro no reaparece intacto, se conservan las poses guardadas, reconstruyen las mismas capas y no se reproduce el golpe ni el polvo.
3. Quitar el apoyo de una pieza dormida sin mirarla: se reactiva si el soporte estaba configurado para cambiar. Un bloque definitivo no puede ejercer de apoyo mutable sin una transición explícita.
4. Comparar misma escena, semilla, recorrido y resolución en RTX 3060: activos/dormidos/estáticos/visuales, número de proxies y pares, tiempo CPU de física p50/p95 y peor paso, GPU por cuadro si hay temporizadores, costo de reentrada y bytes guardados. Registrar la primera línea base antes de fijar límites; 16,67 ms es el presupuesto de todo el cuadro a 60 FPS, no del solver.

## Hito 2: grieta que abre antes de separar

El ensayo FEM identifica una cara de posible apertura. El siguiente paso físico es abrir caras existentes con tracción normal de apertura y un umbral o ley cohesiva controlados; no desplazar vértices a mano para mostrar una raya. Primero comprobar conectividad, como prueba de topología independiente del solver:

- Anillo de cuatro tetraedros `abpq, abqr, abrs, absp`; `a=(0,0,-1)`, `b=(0,0,1)`, `p=(1,0,0)`, `q=(0,1,0)`, `r=(-1,0,0)` y `s=(0,-1,0)`. Orientar cada tetraedro con volumen firmado positivo.
- Intacto: 1 isla, 6 nodos. Cortar `abq`: 1 isla, 7 nodos, se separa solo `q`. Cortar también `abs`: 2 islas, 10 nodos. Decidir copias por vecindad de caras intactas alrededor de **cada nodo**, no por el número de islas de todo el sólido.
- Al cambiar conectividad, comprobar normales opuestas, masa y momento conservados, y ninguna separación instantánea sin integrar. Después medir apertura y redistribución de tensión; un control de compresión pura no debe activar una ley de apertura. El pico de una entalla aguda en una malla no es un umbral de material convergido.
- Cuando un fragmento realmente se desconecte, estudiar cuándo conviene pasarlo a un rígido con proxy. El primer corte seguirá caras de la malla; no implica remallado general ni trayectorias independientes de la discretización.

## Orden de integración

**Persistencia y colisiones por rol → grieta parcial reproducible → material calibrado → detalle interior y efectos → escena de estrés.** Así las mejoras de fractura alimentan el mismo sistema que hoy puede consumir un muro prefracturado, sin pagar por mantener toda la ruina despierta.

Referencia de flujo: [SideFX: geometría de fractura, restricciones y proxies](https://www.sidefx.com/docs/houdini/dyno/fracturing.html). Referencia de investigación: [Parker y O’Brien: deformación y fractura en tiempo real](https://graphics.berkeley.edu/papers/Parker-RTD-2009-08/Parker-RTD-2009-08.pdf). Las pruebas y los hitos anteriores son del diseño de PlusD, no una descripción del solver privado de Houdini.
