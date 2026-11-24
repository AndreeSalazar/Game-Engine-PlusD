# Embarcadero PlusD

Sector de prueba original con un muelle modular de unos 13 m y grupos de piedras y juncos a lo largo de unos 45 m de ribera. Desde el punto de inicio, sigue hacia el agua y mira de lado hacia los faroles y las barandas. Las piezas de entorno son decorativas. El jugador se apoya en el terreno y la escena todavía no tiene colisión en tablas y postes.

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend dx12 -Project 'Embarcadero PlusD'
```

El proyecto trae `Assets/Environment/Dock.glb` y `Assets/Environment/Shore.glb`, generados por `tools/make-dock.py` con Blender. Los tablones secos, blanqueados y mojados, y la piedra húmeda tienen mapas originales de color y normales. Los faroles usan emisión de superficie. Las decoraciones de la escena declaran una ruta GLB relativa y una posición horizontal en metros. PlusD calcula la altura del terreno en ese punto y valida las rutas.

`water.planar_reflections` habilita una vista de reflejo a media resolución por eje. Renderiza cielo y modelos visibles por encima del agua. La ondulación desplaza las muestras y el borde vuelve gradualmente al cielo cuando el reflejo sale del área de captura. La prueba visual consiste en caminar de lado mirando el poste a ras del agua. El pase omite terreno y marcadores.

Las decoraciones pueden declarar `lamps` y `contacts` con coordenadas relativas a su origen GLB. Los dos faroles tienen luces puntuales cálidas con aporte difuso y especular en los materiales y brillos especulares sobre las ondas. Para comparar, mira el agua del lado de un farol conforme cambia el ángulo de la cámara. El muelle y la ribera usan 20 huellas de oclusión local bajo postes y piedras. Las huellas se aplican a caras orientadas hacia arriba y se desvanecen por distancia horizontal y vertical. El método usa anclajes fijos de la escena. Las luces puntuales todavía no emiten sombras propias.

La pieza opcional `Historic Miscellaneous Stand Wood Old 05` de Quixel Megascans se incorpora con `ProjectSettings/LocalModels.json`. Se eligió GLB convertido de calidad media en Fab. La descarga fuente conserva sus mapas, y `tools/prepare-static-glb.py` exporta una copia para el raster actual con color base. La fuente y la copia procesada se guardan en `Assets/Source/Fab/` y `Assets/Imported/Fab/`, excluidas de Git. Usa un permiso que cubra la integración en PlusD para cada asset externo.
