# Family time test

Proyecto de contenido de Family Time para Game PlusD. `sandbox` abre esta carpeta y conecta sus datos con los crates de terreno, juego, animación y render.

| Ubicación | Contenido |
| --- | --- |
| `ProjectSettings/Project.json` | Nombre, tamaño lógico de ventana y escena de arranque. |
| `Assets/Scenes/Morning.scene.json` | Semilla, posiciones del inicio, comida, cachorro, tronco y cama, y duración de la jornada. |
| `Assets/Imported/` | GLB locales convertidos. `Props/log1.glb` y `Props/bed_small.glb` son recursos recuperados de la build. |
| `Assets/Source/` | Mallas y texturas extraídas del tronco, la cama y el primer árbol. |

`Source` e `Imported` se excluyen de Git para conservar localmente los archivos recuperados de la build de referencia. La escena versionada usa los modelos de prueba integrados cuando `pup_model`, `prop_model` y `day.bed_model` son `null`.

## Abrir y editar

Desde la raíz de Game PlusD, ejecutar:

```powershell
.\tools\plusd.ps1 -Run -Project ".\Family time test"
```

Para usar el tronco original una vez, pasar la ruta por línea de comandos.

```powershell
.\tools\plusd.ps1 -Run -Project ".\Family time test" -Prop ".\Family time test\Assets\Imported\Props\log1.glb"
```

Para seleccionarlo en la escena, cambiar `prop_model` a `"Assets/Imported/Props/log1.glb"` en `Morning.scene.json`. Las rutas de escena y modelos son relativas a la raíz de este proyecto. Las posiciones se escriben como `[x, z]` en metros. El terreno aporta la altura al iniciar.

`-Seed`, `-Model` y `-Prop` permiten probar valores de arranque desde PowerShell. La lógica del juego, la consulta de suelo y el render se implementan en Rust. Los JSON definen la escena y sus recursos.

## Jugar el primer día

Camina con **WASD** y mira con las **flechas**. Acércate a la comida y pulsa **E** para recogerla. Pulsa **E** junto al cachorro para alimentarlo y junto a la cama para asignársela. La cama está a la derecha del cachorro al acercarte desde el inicio. La jornada dura 90 segundos. Al anochecer, el cachorro con cama asignada se acuesta y el título indica qué necesidades quedaron cubiertas. **R** reinicia la jornada. El reloj se pausa mientras usas la vista orbital o la ventana está minimizada.

En `Morning.scene.json`, `day.duration_seconds` ajusta la duración para probar el ciclo. Si tienes la exportación local, pon `"Assets/Imported/Props/bed_small.glb"` en `day.bed_model` para usar la cama original. `day.bed_surface_height` indica la altura del colchón sobre el suelo en metros. El cachorro integrado incluye `Sleep`. Los modelos externos con solo `Idle` y `Celebrate` usan `Idle` al colocarse sobre la cama.
