# Family time test

Proyecto de contenido de Family Time para Game PlusD. `sandbox` abre esta carpeta y conecta sus datos con los crates de terreno, juego, animación y render.

| Ubicación | Contenido |
| --- | --- |
| `ProjectSettings/Project.json` | Nombre, tamaño lógico de ventana, escena de arranque, sensibilidad del ratón y ganancia de audio. |
| `Assets/Scenes/Morning.scene.json` | Semilla, posiciones del inicio, comida, cachorro, tronco, árbol y cama, y duración de la jornada. |
| `Assets/Imported/` | GLB locales convertidos en `Props/`, `Characters/` y `Vegetation/`. |
| `Assets/Source/UnityRecovered/` | Recuperación por lote de la build. `Media/` guarda archivos exportados, `Structure/` guarda datos de Unity y `manifest.json` los relaciona con el contenedor y PathID de origen. |
| `ProjectSettings/LocalModels.json` | Selección local de modelos recuperados para los campos que la escena deja vacíos. |
| `ProjectSettings/LocalAudio.json` | Selección local de audio recuperado. Incluye el efecto de comida y el banco de pasos de pasto. |

`Source`, `Imported`, `LocalModels.json` y `LocalAudio.json` se excluyen de Git. La escena usa primero los recursos que declara. Para los campos vacíos, busca la selección local y luego los recursos integrados.

## Abrir y editar

Desde la raíz de Game PlusD, ejecutar:

```powershell
.\tools\plusd.ps1 -Run -Project ".\projects\Family time test"
```

Para seleccionar el personaje, el tronco, la cama, la ración y el árbol originales localmente, guardar los campos correspondientes en `ProjectSettings/LocalModels.json` con los GLB en las rutas indicadas.

```json
{
  "pup_model": "Assets/Imported/Characters/wolf_girl.glb",
  "prop_model": "Assets/Imported/Props/log1.glb",
  "bed_model": "Assets/Imported/Props/bed_small.glb",
  "food_model": "Assets/Imported/Props/chicken_drumstick.glb",
  "hud_atlas": "Assets/Imported/UI/family-time-hud.png",
  "tree_models": ["Assets/Imported/Vegetation/tree01-near.glb", "Assets/Imported/Vegetation/tree01-far.glb"]
}
```

Las rutas de escena y modelos son relativas a la raíz de este proyecto. Las posiciones se escriben como `[x, z]` en metros. El terreno aporta la altura al iniciar.

`-Seed`, `-Model` y `-Prop` permiten probar valores de arranque desde PowerShell. La lógica del juego, la consulta de suelo y el render se implementan en Rust. Los JSON definen la escena y sus recursos.

## Jugar el primer día

Camina con **WASD**. Haz **clic izquierdo** en la ventana para mirar con el ratón y pulsa **Esc** para liberarlo. También puedes mirar con las **flechas**. En `ProjectSettings/Project.json`, `mouse_sensitivity` se expresa en radianes por unidad de movimiento relativo. Un valor mayor aumenta el giro.

Acércate y apunta con la mira. Cuando se vuelva dorada, pulsa **E** para recoger la comida o alimentar al cachorro. La jornada dura 90 segundos. Al anochecer, el cachorro con cama asignada se acuesta y el título indica qué necesidades quedaron cubiertas. **R** reinicia la jornada y la obra. El reloj se pausa mientras usas la vista orbital o la ventana está minimizada.

Para construir la cama, pulsa **B** y busca el sitio azul a la derecha del cachorro. Pulsa **E** al apuntarle desde cerca para colocar el plano. Recoge madera del tronco con **E** y apórtala al plano con la misma tecla. Cuando cambie a verde, apunta al plano y pulsa **M** tres veces. La cama terminada aparece en el sitio y se asigna con **E**. Puedes recoger la madera al pasar por el tronco antes de colocar el plano. El título de la ventana indica el estado de la obra.

`day.bed_wood_required` activa la construcción y define el costo entre 1 y 16 unidades. El tronco situado en `prop` aporta las unidades. Las escenas que omiten ese ajuste empiezan con la cama colocada.

`food_model` selecciona la ración 3D. Puedes declararla en la escena o en `LocalModels.json`. Si omites ambas rutas, aparece el marcador de prueba. El GLB se centra en el punto de recogida y se oculta al recoger la ración o al llegar la noche.

En `Morning.scene.json`, `day.duration_seconds` ajusta la duración para probar el ciclo. Si tienes la exportación local, pon `"Assets/Imported/Props/bed_small.glb"` en `day.bed_model` para usar la cama original. `day.bed_surface_height` indica la altura del colchón sobre el suelo en metros. El cachorro integrado incluye `Sleep`. Los modelos externos con solo `Idle` y `Celebrate` usan `Idle` al colocarse sobre la cama.

Al alimentar al personaje se reproduce `feed_sound`. Puedes asignar un WAV PCM16 mono o estéreo desde la escena o desde `LocalAudio.json`. Las rutas se resuelven desde la raíz del proyecto. `audio_gain` en `Project.json` controla el volumen de `0` a `1`. Si falta una salida de audio, el juego registra el error y abre en silencio.

Al caminar en primera persona suena un paso cada 1,5 metros recorridos. `step_sounds` acepta una lista de WAV y reproduce las variantes en el orden de la lista. El proyecto local usa cinco pisadas de pasto de la build. Si el campo se omite, se usa el paso de prueba integrado. Una lista vacía desactiva los pasos. La escena tiene prioridad sobre el ajuste local. Los WAV externos del banco comparten un presupuesto de 32 MiB.

## Recuperar una build de Unity

Con Python 3.12 y UnityPy 1.25.4, ejecutar desde la raíz del motor.

```powershell
python ".\Construcción para blender\Python\Utilidades\FamilyTime\recover-family-time.py" "C:\Users\Salazar\Downloads\Nueva carpeta (2)"
```

El script trabaja en lectura sobre `FamilyTime_Data`. Copia sus contenedores y archivos de datos asociados, exporta los medios y escribe el manifiesto al completar la recuperación. Para otra pasada, usar `--output` con una carpeta nueva. Los OBJ, PNG, WAV y datos de Unity son fuentes para preparar los recursos de PlusD. La escena usa los GLB validados de `Imported/`.

Ejecutar `python ".\Construcción para blender\Python\Utilidades\FamilyTime\convert-ration.py"` para generar la malla texturizada de la ración y su procedencia en `Assets/Imported/Props/`.

Ejecutar `python ".\Construcción para blender\Python\Utilidades\FamilyTime\convert-hud.py"` con Pillow para generar el atlas de la interfaz en `Assets/Imported/UI/`. `hud_atlas` en `LocalModels.json` activa los marcos, la tipografía Neuton Cursive y el icono de comida recuperados. Los proyectos sin ese ajuste usan el HUD de prueba.

Con esa recuperación disponible, ejecutar `node tools/content/convert-wolf-girl.mjs` con Node.js 22.2 o posterior para regenerar el GLB del personaje y su procedencia. La malla, el albedo, el esqueleto, los pesos y las pistas esqueléticas de `wolf_girl_headpats_idle` vienen de la build. Cerca de Wolf Girl, apunta al personaje y pulsa **H** durante el día para reproducir el clip de cinco segundos. Al terminar vuelve a la espera. Los clips de espera, celebración y sueño son animaciones de prueba de PlusD. Los canales faciales y los efectos del shader de Unity quedan pendientes.

Ejecutar `python ".\Construcción para blender\Python\Utilidades\FamilyTime\convert-tree.py"` con Pillow instalado para generar los dos GLB del árbol y su procedencia. La variante cercana conserva el tronco y reconstruye las tarjetas de follaje con la textura y los anclajes originales. El color de la copa es aproximado. La variante lejana usa una vista del atlas original en un plano que gira hacia la cámara.

En `Morning.scene.json`, `tree.position` coloca el árbol del campamento y `tree.lod_pixels` fija la altura estimada en píxeles para el cambio de variante. El valor inicial es `90`. Usa `0` para mantener la malla cercana. **F1** alterna entre las vistas de primera persona y orbital para comparar ambas variantes desde el punto de inicio. Si ya habías convertido los árboles, vuelve a ejecutar `python ".\Construcción para blender\Python\Utilidades\FamilyTime\convert-tree.py"` para aplicar el ajuste de color a los dos GLB locales.

## Detalle del terreno

`terrain_lod_pixels` en `ProjectSettings/Project.json` controla el umbral para la estimación de error geométrico en pantalla. El valor inicial es `1.5`. Un valor menor conserva más detalle y `0` usa la malla completa para cada bloque visible. Para probar un valor al arrancar, usar `.\tools\plusd.ps1 -Run -Project ".\projects\Family time test" -TerrainLodPixels 0.75`. Los primeros 40 m horizontales conservan el detalle completo para mantener la correspondencia con las consultas de suelo.

## Vegetación y HUD

`vegetation.trees` y `vegetation.grass` definen áreas editables. Cada una recibe límites X/Z en metros, `grid` con un candidato por celda y `scale` con el rango de tamaño. Los lotes excluyen el suelo bajo el agua. Los árboles del bosque usan los dos modelos declarados en `LocalModels.json`. El pasto usa una malla procedural. El cambio de árbol se mezcla por píxeles entre el 85 % y el 115 % del umbral `tree.lod_pixels`. El pasto pierde cobertura entre 28 y 38 m de la cámara. Omitir `vegetation` conserva la escena con un solo árbol si está configurado.

El HUD de primera persona muestra la fase del día, el cachorro de prueba y el estado de la ración. **E** actualiza el estado al recoger o alimentar. **F1** libera la vista orbital del HUD. **R** vuelve a la mañana.

### Cámara profesional durante el juego

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend vulkan -Project '.\Family time test'
```

**F6** cambia el perfil desde la vista actual. Puedes seguir moviéndote e interactuando. **F7** cambia de lente y **F8/F9** ajustan la exposición. **F10** alterna sombras adaptativas, referencia 5 × 5 y estándar 3 × 3, con la misma lente y exposición. El título indica el filtro activo.

Para comparar, mantén la cámara quieta frente al borde de una sombra durante el día. El filtro adaptativo toma nueve muestras centrales y añade las 16 exteriores cuando detecta una transición. La referencia toma las 25 y permite detectar detalles que solo caen en el anillo exterior. Los tres filtros comparten el mapa de sombras del juego.

## Sombras

Las sombras direccionales se ajustan con `shadow_resolution` en `ProjectSettings/Project.json`. Usa `512`, `1024`, `2048` o `4096` para el tamaño del mapa, y `0` para desactivar. El pase cubre la zona cercana en primera persona durante el día. Los árboles conservan el recorte de la copa al proyectar sombra.

## Agua del valle

`water` en `Morning.scene.json` define una superficie horizontal. `min` y `max` acotan sus coordenadas X/Z en metros y `level` indica la cota Y en metros. La escena incluye una depresión a la izquierda del campamento con cota de 8,45 m para la semilla 8941. **F1** permite verla completa. Cambiar la semilla puede dejar esa ubicación seca o alterar la orilla.

El agua usa la profundidad del cuadro opaco para el borde, la transparencia y el color. Las ondas son de sombreado y el reflejo toma el color del cielo. La superficie es visual y se muestra desde arriba. Quitar `water` u optar por `"water": null` desactiva el pase.
