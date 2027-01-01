# Proyectos de juego en Vulkan nativo

Para iluminar una capa voxel PBR consulta [Luz de mundo](LUZ-DE-MUNDO.md). Permite elegir iluminación clásica, raster con reflejos temporales o rayos por software.

Para preparar todas las capas sin ventana usa `tools/plusd.ps1 -Offline -Backend ash -InspectProject -Project 'projects/Zona Cero'`. La [ley de ingeniería de PlusD](LEY-DE-INGENIERIA-PLUSD.md) explica el informe HOST, el presupuesto opcional y las capturas de sombras.

Una carpeta con un manifiesto y un sector puede vivir fuera del repositorio. El proyecto decide el nombre, la ventana, el sector inicial y los ajustes de juego. El ejecutable conserva la ventana, los eventos y la presentación. La sesión mantiene la cámara y conecta la simulación con el renderer.

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend ash -Project 'projects/Zona Cero'
.\tools\validation\window\vulkan_resize_test.ps1 -Project 'projects/Zona Cero'
```

El primer comando ejecuta los controles previos y pasa la carpeta a `plusd-vulkan --project`. El segundo verifica la ventana del ejecutable ya generado. Los selectores de arranque `-Project`, `-Sector`, `-Seed` y `-Model` son excluyentes en ash. Las opciones del sandbox WGPU se procesan por su propio lanzador.

## Torre de entrenamiento y Director

En el sector de torre, `W + F` inicia el ascenso, `A` y `D` desvían la carrera, soltar `F` separa al actor y `E` reinicia el recorrido. El proyecto puede asignar ocho entradas a `animation_director.presentation.traversal`. El orden es ascenso, órbita derecha, órbita izquierda, cornisa, salto, recepción, impulso y guardia. Los nombres pertenecen al banco del proyecto.

Con los dos últimos clips asignados, mantener `B` en reposo activa la guardia. La cámara gira si dispone de espacio y vuelve al soltar la tecla o empezar a caminar. El impulso se toma de los últimos 1,94 m de aproximación frontal. Para el salto se estima la duración usando la velocidad inicial, la gravedad y la altura de la posible plataforma. Por debajo de 0,56 s el Director usa la cola de recepción del clip de salto. La colisión real sigue decidiendo dónde cae el actor. El proyecto puede dejar `air_tail` en `null` si ya recoge las piernas al final de su clip.

La capa 260 de la torre aloja trazos temporales de hasta 408 vértices. Se libera al terminar el gesto. El coste incluye reemplazar la geometría visible en los cuadros con trazos. Para probar con entradas fijas se usan `PLUSD_VK_ENTRADA_FIJA=1`, `PLUSD_VK_VALIDATION=1`, `PLUSD_VK_FRAMES` y una ruta de `PLUSD_VK_ENCUENTRO` en el entorno de prueba.

| Ruta | Cuadros | Comprobación |
| --- | ---: | --- |
| `entrada` | 462 | Guardia, vuelta al seguimiento y despegue lateral |
| `tower` y `left` | 420 | Recorrido de ambos sentidos hasta la cubierta |
| `kick_low` | 156 | Recepción corta sin giro |
| `kick` | 282 | Salida a la plataforma lateral |
| `kick_high` | 304 | Giro desde altura y caída al pie de la torre |
| `switch` y `switch_left` | 545 | Guardia, salida directa, dos cambios de lado y llegada a la cubierta |

La verificación de la aplicación incluye las transiciones con y sin los dos clips opcionales, cuatro alturas de lanzamiento y el límite de geometría. Las pruebas de vista requieren el contenido de una torre y el ejecutable ash en el equipo de destino.

### Enlaces y trazo exterior

Con las ocho entradas de recorrido se puede declarar `animation_director.presentation.traversal_links` como cuatro nombres de clip en este orden.

1. Salida desde la guardia al avanzar tras mantener B más de 0,60 s.
2. Recuperación en reposo al soltar B.
3. Cambio de apoyo hacia la derecha.
4. Cambio de apoyo hacia la izquierda.

Un cambio de lado interpola la velocidad tangencial durante 0,34 s. Se admite un paso por neutro de hasta 65 ms. Soltar el muro o entrar en la cornisa cancela el gesto. El Director conserva el límite de 128 clips por banco. Una escena puede preparar su propia selección para reservar cuatro huecos sin cambiar el banco de otras escenas.

El ajuste opcional `animation_director.presentation.live_ink` habilita la tinta de anticipación. En la torre sigue la carga, la salida, el impulso y el cambio de lado. En combate consume la tensión de la descarga. El shader marca los fragmentos visibles del actor principal con magnitud 8 en `sceneMotion.w` mientras dura el efecto. Conserva las tres componentes de movimiento y la prueba de validez temporal. El compositor consulta hasta ocho vecinos de cobertura y compara la profundidad antes de pintar fuera del actor. El ruido cambia a 12 Hz con el reloj de la escena. El trazo comparte la prioridad del efecto de carga frente al mapa y al golpe de tinta. No se reserva otra imagen de pantalla.

## Manifiesto

Ejemplo de `ProjectSettings/Project.json` para una escena caminable con combate. Se pueden omitir los dos bloques opcionales o campos individuales. La escena define sus mallas, colisiones, oleadas, punto de recogida y salida.

```json
{
  "format_version": 1,
  "name": "Zona Cero",
  "start_scene": "Assets/Muelle.scene.json",
  "window_size": [1280, 720],
  "controller": {
    "walk_speed": 1.8, "turn_speed": 1.6,
    "height": 1.67, "shoulder": 0.63, "distance": 2.8,
    "pitch": 0.08, "vertical_fov_deg": 60
  },
  "combat": {
    "max_health": 100, "magazine": 30, "reload_seconds": 1.45,
    "shot_interval": 0.11, "damage": 14, "heavy_damage": 32,
    "wave_delay": 2, "pickup_radius": 1.35, "exit_radius": 2
  }
}
```

- JSON UTF-8 de hasta 64 KiB. Nombre de 1 a 96 bytes, sin controles. La escena debe resolver a un archivo real dentro de Assets. Se rechazan los campos desconocidos. La ventana lógica admite de 320 × 240 a 7680 × 4320.
- `controller` requiere `world_walk`. Velocidad de 0,2 a 6 m/s, giro de 0,1 a 6 rad/s, altura de 0,4 a 3 m, hombro de −1 a 1 m, distancia de 0,6 a 5 m, inclinación de −1 a 1 rad y campo vertical de 35 a 100 grados. Sin bloque y sin combate se conserva la cámara de paseo.
- `combat` requiere `outbreak`. Vida y daño de 1 a 255, cargador de 1 a 120, recarga de 0,1 a 10 s, intervalo de disparo de 0,07 a 3 s, pausa entre oleadas de 0 a 30 s y radios de 0,25 a 5 m. El combate nativo avanza a 15 pasos por segundo. Los tiempos efectivos se cuantizan a pasos enteros.
- Los cambios se aplican al abrir el proyecto. Reiniciar una partida conserva la configuración cargada. El proyecto evita los modos de comparación del paseo, la iluminación de prueba, la referencia 2× y los atajos H y F6. Se conservan las variables de límite de cuadros y validación.
- `-Sector` mantiene la inspección directa y los valores históricos de cámara y combate. El sandbox WGPU comparte la resolución de rutas pero requiere su formato de escena y sus propios ajustes.

## Superficies y luz local en Vulkan

El campo opcional `surface_quality` del proyecto admite `high` por defecto o `standard`. Una escena sin capas texturizadas conserva su presentación. En `layers`, la capa 436 emite su color lineal y la 437 admite un atlas PBR estático. El valor 435 queda reservado a la puerta animada del refugio.

- El atlas requiere una sola capa ASH2. Cada vértice añade U, V y un código entero al formato ASH1. Los tres vértices de cada triángulo comparten código. Los bits 0 y 1 eligen un cuadrante en orden de filas y el bit 2 habilita una película húmeda. Las UV se repiten dentro del cuadrante.
- Para `Suelo.ashmesh`, los dos archivos contiguos son `Suelo.color.rgba` con RGB sRGB y oclusión lineal en A, y `Suelo.surface.rgba` con normales tangentes XY, rugosidad y metalicidad lineales. Cada archivo suma 22 364 160 bytes en seis niveles RGBA8 desde 2048² hasta 64². Reservar 32 píxeles de margen por lado y cuadrante en el nivel superior.
- En alto, el atlas ocupa los dos recursos de textura del personaje. El cargador rechaza su uso simultáneo por un actor texturizado. En estándar, PlusD emplea el color de vértice de la malla como material 9, sin leer los dos mapas. Se conserva la emisión.
- En `Sector.scene.lights.json`, una sola de las ocho luces puede llevar `"shadow": {"direction":[0,-1,0.6],"half_angle_degrees":65}` en escenas con objetos. La dirección debe ser finita y no nula, el semiángulo de 15 a 75 grados y el radio de 0,15 a 64 metros. Se usa un mapa local de 1024² y los volúmenes de oclusión para las demás luces y fuera de la proyección. El coste incluye volver a dibujar la geometría que proyecta sombras.
- Para comparar imágenes, definir `PLUSD_VK_FRAMES=48`, `PLUSD_VK_VALIDATION=1` y `PLUSD_VK_CAPTURA_PNG` con una ruta PNG de escritura permitida. Ejecutar el lanzador con `-Offline -Run -Backend ash -Project` y la carpeta del proyecto. Usar `PLUSD_GPU_TIMINGS=1` en otra ejecución más larga para medir medias por grupos de 60 cuadros.

## Horda animada

El campo opcional `outbreak.animation` nombra un archivo de animación dentro del directorio del sector. El número y el orden de vértices deben coincidir con la malla ASH1 de `outbreak.mesh`. Sin el campo se conserva el desplazamiento simplificado del prototipo.

El formato VZR1 usa orden de bytes little-endian. Comienza con cuatro bytes ASCII VZR1 y tres enteros u32 que indican vértices, huesos y cuadros por clip. Por vértice se guardan cuatro índices u16, cuatro pesos u16 que suman 65535 y una palabra u32 reservada para material. Siguen los clips de marcha, ataque, impacto y caída. Cada cuadro contiene por hueso una matriz afín 3 × 4 de f32 por filas, de posición de reposo a posición animada en metros, Y arriba y frente −Z. Para normales se usa la parte lineal de la matriz, con huesos rígidos.

El lector limita cada archivo a 4 MB, 12 000 vértices, 256 huesos y 64 cuadros por clip. Limita la caché de poses a dos millones de muestras de seis f32. Se calcula una sola vez al abrir el sector y se comparte entre las instancias. Cada paso de simulación interpola las poses según distancia, impacto y alcance. Los caídos dejan de participar en combate inmediatamente.

Para revisar una partida determinista, ejecutar un proyecto de combate con `PLUSD_VK_ENCUENTRO=1` y `PLUSD_VK_FRAMES=480`. Se avanza a 60 pasos por segundo de tiempo simulado y se dispara en tres momentos. El combate conserva su reloj de 15 Hz. Con `PLUSD_VK_SECUENCIA` apuntando a un directorio vacío existente, se guarda una toma PNG cada cuatro cuadros en repeticiones de hasta 900 cuadros. Mantener estas variables fuera del arranque interactivo.

La separación permite ajustar o reemplazar contenido sin recompilar. El coste de guardar un ejecutable local es que hay que actualizarlo después de cambiar código Rust. Para obtenerlo, verificar la compilación con el lanzador anterior y copiar únicamente el ejecutable comprobado al directorio de ejecución del juego. El arranque local recibe `--project` con la carpeta del juego. Los binarios de desarrollo y las fuentes privadas quedan fuera del control de versiones.

## V01 · Capas de vóxeles

En `layers`, una entrada como `{"file":"Patio.vxl","material":9,"bounds":[-4,-4,4,4]}` carga un volumen JSON de PlusD. La extensión distingue la receta del formato binario ASH. Ejemplo de una base con un resalte y un hueco.

```json
{
  "version": 1,
  "cell": 0.1,
  "palette": [{"rgb":[82,107,125]}, {"rgb":[255,150,42],"glow":2.8}],
  "boxes": [[-20,0,-20,20,1,20,1], [-4,1,0,4,8,2,2], [-2,3,0,2,6,2,0]]
}
```

La escala se expresa en metros por celda de 0,005 a 4. Cada caja usa mínimos incluidos XYZ, máximos excluidos XYZ y el índice de color a partir de 1. El 0 vacía celdas. Gana la última escritura. La paleta admite hasta 255 colores RGB de 8 bits, con emisión lineal opcional hasta 16. Para asfalto húmedo usa `wet:true` sin emisión, material 437 y el par de atlas del mismo nombre base. En Estándar se usa el color de la paleta. Se conservan las sondas explícitas y las colisiones 2D del sector. El autor debe generar también las huellas en `obstacles`. La capa no admite `irradiance_from_mesh`.

La aplicación construye bloques dispersos de 16³ al entrar en la zona, consulta vecinos incluso entre bloques y fusiona rectángulos coplanares del mismo índice. Solo la malla resultante queda en el renderer. El volumen es estático. Límites por capa de 4 MB, 65 536 cajas, coordenadas entre −32 768 y 32 768, 16 777 216 escrituras de celda, 4096 bloques y un millón de vértices. El coste de generación se paga al cargar la capa.

## Lluvia en sectores con luz de día

Configura `daylight.weather` en el JSON de la escena. Con composición activa se dibuja precipitación moderada para `drizzle` y `thunderstorm`, intensa para `rain`, `shower` y `hurricane`. Usa `clear` para apagarla. La vista de diagnóstico de materiales y el entorno de nieve conservan su propia presentación.

El pase de composición lee la cámara y el reloj del cuadro, recorta las gotas por profundidad y calcula destellos con las luces locales. Dos familias de planos en coordenadas de mundo aproximan las gotas cercanas. Una cortina de lluvia dependiente de la nubosidad cubre el fondo. Las superficies recubiertas del atlas PBR añaden ondas y salpicaduras. La película húmeda del material puede persistir con cielo despejado.

Las cajas de `irradiance_occluders` también cortan la lluvia bajo su cara superior dentro de su proyección XZ. Al colocar una cubierta hay que ajustar su caja a la geometría porque también afecta a la luz indirecta. El límite de la escena sigue en 16 cajas. Para comprobarlo, compara la misma cámara en `rain` y `clear` con una superficie expuesta junto a una cubierta.

## Caída articulada opcional

Un encuentro con animación VZR1 admite `outbreak.ragdoll` con tres listas. `anchors` contiene tuplas `[hueso,[x,y,z],radio]` en la pose de referencia y en metros. `links` conecta índices de anclajes por distancia. `segments` asigna a cada hueso un par de anclajes ordenado de proximal a distal. Todos los índices empiezan en cero.

El ejecutable conecta el clip y la puntería con `plusd_physics::ragdoll::Body`. Se realizan cuatro pasos de 1/60 s por actualización de combate. Los centros chocan con el suelo plano y las columnas de cobertura. Las rotaciones de los segmentos se aplican con los cuatro pesos existentes. La caída dura hasta 1,65 s y termina antes si cambia la oleada. No hay límites anatómicos angulares ni contacto entre cuerpos. Si no se proporciona perfil se usa el cuarto clip.

Comprobar con `tools/plusd.ps1 -Offline -Backend ash`. Los tests de volumen cubren la orientación de los triángulos, caras interiores en coordenadas negativas, excavación y presupuestos. La prueba de física verifica la distancia entre centros, la gravedad y el límite de pared.
