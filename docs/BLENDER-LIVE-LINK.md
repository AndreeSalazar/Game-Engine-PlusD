# Crear en Blender y ver el resultado en PlusD

**Estado 🟡 · Diseño y lista de pruebas.** Hay generadores en Python y un visor Vulkan. La conexión en vivo está pendiente. Este plan complementa el [roadmap](ROADMAP.md) y respeta la [organización del motor](ORGANIZACION.md).

## El primer minuto de trabajo que buscamos

Abres una habitación en Blender y arrancas una vez la versión ya compilada de PlusD. En Blender seleccionas la colección de prueba y conectas la vista. Arrastras una silla y ves su sombra desplazarse en la ventana del juego. Al recorrer la línea de tiempo, la puerta gira sobre la bisagra. Pausas, cambias el ancho de la puerta y vuelves al mismo fotograma para revisar si roza el marco.

Blender conserva la escena editable. PlusD muestra el resultado con la cámara, los materiales y el renderer del juego. Empezar con dos ventanas permite usar el visor existente y reconectar sin perder el trabajo de Blender. Si alternar ventanas dificulta la edición, el siguiente paso será evaluar un panel dentro de Blender que muestre la imagen producida por PlusD. Medir antes el coste de transferir esa imagen y el retardo del cursor.

## Qué se automatiza y por qué

| Responsable | Entrada | Resultado y motivo |
| --- | --- | --- |
| Artista en Blender | Referencias, escala y composición | Decide silueta, uso, materiales y movimiento. Conserva una copia editable de los ajustes manuales. |
| Python en Blender | Receta, versión, parámetros y semilla | Genera piezas repetibles con UV, materiales, pivotes y variantes. Regenera solo lo seleccionado para proteger los retoques. |
| Conexión local de edición | Colección elegida y cambios evaluados en Blender | Envía datos a la vista abierta. Evita repetir la exportación manual y la carga de toda la escena por cada movimiento. |
| PlusD en Rust | Datos validados y acciones del jugador | Presenta la escena con Vulkan y ejecuta el juego. Una misma ruta de dibujo permite comparar la vista en vivo y el resultado preparado. |

Cambiar contenido compatible no debería requerir recompilar Rust. Cambiar código del motor puede requerirlo. La vista en vivo también necesita convertir y transferir datos, aunque no escriba un GLB intermedio por edición. Al publicar, una tarea independiente preparará y validará los assets persistentes para que el juego funcione sin el complemento, Python ni Blender.

## Primer contrato de Live Link

1. **Conectar.** Un complemento de Blender inicia una sesión local explícita y unidireccional hacia PlusD. Acuerda versión, metros, ejes, orientación y tiempo. Envía una copia inicial de la colección con identificadores estables, jerarquía, geometría y materiales compatibles.
2. **Editar.** Una transformación transmite identificador, revisión y matriz local. Una instancia comparte la malla de origen. Al editar vértices o modificadores se sustituye la malla evaluada afectada. Un cambio de material actualiza su referencia. Borrar retira la instancia. Agrupar cambios rápidos y conservar la revisión más reciente evita acumular trabajo al arrastrar.
3. **Mover.** En edición manda el tiempo de Blender. Traducir fotograma y tasa de reproducción a segundos y aplicar la pose evaluada, incluso al retroceder. En modo juego manda PlusD. La interacción y la física controlan la puerta. Al volver a editar se restaura la última escena de Blender sin guardar la simulación sobre el original.
4. **Recuperar.** Validar tamaños, índices, valores finitos y referencias antes de presentar. Ante un dato inválido mantener la última versión válida e identificar la pieza. Al reconectar pedir una copia completa para eliminar duplicados y objetos obsoletos. El canal solo acepta datos de escena.

## Carriles y pruebas de salida

Cada fila propone un cambio independiente. Las rutas indican quién sería responsable al implementar el cambio. Los controles de la [guía de organización](ORGANIZACION.md) se aplican por separado de la comprobación visual.

| Carril | Qué hace y por qué | Qué consume y entrega | Archivos dueños | Prueba de salida |
| --- | --- | --- | --- | --- |
| BL01 · Pieza | Automatiza una puerta para probar escala y giro | Ancho, alto, espesor y semilla → marco, hoja, bisagra y material | Python en `Construcción para blender\Python/Entornos/`, escena en `projects/Test 3D World/Assets/` | Regenerar dos veces, comparar dimensiones, pivote y materiales. Abrir la pieza preparada en el juego. |
| BL02 · Vista | Sincroniza una colección para editar sin exportación manual | BL01 y P1/P2 → copia inicial y cambios de objetos | Complemento en `Construcción para blender\Python/`, recepción en `src/vulkan/`, recursos en `GPU/VULKAN/plusd-vulkan/` | Mover, duplicar, editar, borrar y reconectar sin reiniciar ni duplicar recursos. |
| BL03 · Movimiento | Comprueba que la vista y el juego coinciden | BL02, tiempo y transformaciones → puerta animada e interactiva | `Construcción para blender\Python/`, `src/vulkan/`, interacción en `crates/plusd-game/` | Comparar puerta a 0°, 45° y 90°, pausar, retroceder y alternar edición y juego. |
| BL04 · Entrega | Separa la edición de la distribución | Escena aprobada y datos P2 → contenido reproducible | `tools/`, `projects/`, pruebas en `tests/` | Cerrar Blender, arrancar el juego y comparar la misma toma y los tres ángulos. |

## Lista de comprobación

- [x] Identificar ejemplos existentes de [arquitectura](../Construcción%20para%20blender/Python/Entornos/make-world-buildings.py) y [muelle modular](../Construcción%20para%20blender/Python/Entornos/make-dock.py).
- [ ] Elegir la habitación y registrar dimensiones, versión de Blender, semilla, licencia y cámara de referencia.
- [ ] Verificar BL01 en el ejecutable antes de abrir la conexión.
- [ ] Completar BL02 con PlusD abierto, sin ejecutar Cargo ni escribir un GLB por cambio. Comprobar que renombrar conserva la identidad.
- [ ] Medir el tiempo desde la edición hasta la presentación, p50 y p95, bytes enviados y memoria para mover una instancia y para cambiar la malla. Registrar equipo, resolución y número de muestras.
- [ ] Probar desconexión, revisión atrasada y malla inválida. Comprobar también abrir, redimensionar, minimizar, restaurar y cerrar la ventana.
- [ ] Completar BL03 y guardar capturas comparables. Verificar que la bisagra permanece fija y la hoja abierta deja pasar al jugador.
- [ ] Completar BL04 con el enlace desactivado y revisar [procedencia y licencias](ASSET-LICENSING.md).

## Ideas para crecer por etapas

| Escala | Próximo experimento | Qué decidir con la prueba |
| --- | --- | --- |
| Mueble | Mesa de dimensiones variables y cajón deslizante | Qué uniones, biseles y límites de movimiento reutilizar. |
| Habitación | Combinar puerta, mesa, sillas y luminarias | Si quedan pasos transitables y se preservan los ajustes manuales. |
| Casa | Generar plantas, fachadas, escaleras y tejados | Qué variantes mantienen accesos, alturas y colisiones coherentes. |
| Personaje propio | Usar poses y clips de P5 para caminar y alcanzar la manilla | Si coinciden manos, pies y tiempos entre Blender y el juego. |
| Barrio | Repetir módulos con semillas distintas, vegetación, instancias y LOD | Cuántas variantes caben en el presupuesto de memoria y cuadro. |
| Región | Cargar y descargar sectores con P6, conservando cambios del jugador | Qué superficie activa puede sostener el equipo al recorrer fronteras. |

Un país es una meta a largo plazo. Para justificar cada salto hay que repetir el recorrido, medir tiempos y memoria, y revisar la variedad visual. Blender puede trabajar en la zona seleccionada mientras PlusD administra los sectores vecinos.
