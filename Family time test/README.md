# Family time test

Proyecto de contenido de Family Time para Game PlusD. `sandbox` abre esta carpeta y conecta sus datos con los crates de terreno, juego, animación y render.

| Ubicación | Contenido |
| --- | --- |
| `ProjectSettings/Project.json` | Nombre, tamaño lógico de ventana y escena de arranque. |
| `Assets/Scenes/Morning.scene.json` | Semilla del valle y posiciones de inicio, comida, cachorro y tronco. |
| `Assets/Imported/` | Assets locales convertidos y listos para cargar. El primer GLB es `Props/log1.glb`. |
| `Assets/Source/` | Mallas y texturas extraídas para conversión. Aquí están los archivos del tronco y del primer árbol. |

`Source` e `Imported` se excluyen de Git para conservar localmente los archivos recuperados de la build de referencia. La escena versionada usa los modelos de prueba integrados cuando `pup_model` y `prop_model` son `null`.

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
