# Embarcadero PlusD

Sector de prueba original con un muelle modular de unos 13 m y grupos de piedras y juncos a lo largo de unos 45 m de ribera. Desde el punto de inicio, sigue hacia el agua y mira de lado hacia los faroles y las barandas. Las piezas de entorno son decorativas. El jugador se apoya en el terreno y la escena todavía no tiene colisión en tablas y postes.

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend dx12 -Project 'projects/Embarcadero PlusD'
```

El proyecto trae `Assets/Environment/Dock.glb` y `Assets/Environment/Shore.glb`, generados por `Construcción para blender/Python/Entornos/make-dock.py` con Blender. Los tablones secos, blanqueados y mojados, y la piedra húmeda tienen mapas originales de color y normales. Los faroles usan emisión de superficie. Las decoraciones de la escena declaran una ruta GLB relativa y una posición horizontal en metros. PlusD calcula la altura del terreno en ese punto y valida las rutas.

`water.planar_reflections` habilita una vista de reflejo a media resolución por eje. Renderiza cielo y modelos visibles por encima del agua. La ondulación desplaza las muestras y el borde vuelve gradualmente al cielo cuando el reflejo sale del área de captura. La prueba visual consiste en caminar de lado mirando el poste a ras del agua. El pase omite terreno y marcadores.

Las decoraciones pueden declarar `lamps`, `contacts` y `light_blockers` con coordenadas relativas a su origen GLB. Los dos faroles aportan luz difusa y especular a los materiales y producen brillos sobre las ondas. Los tablones, barandas y postes usan 17 volúmenes estáticos para bloquear la luz puntual y el brillo que quedaría tapado. El muelle y la ribera también conservan 20 huellas de contacto suaves bajo postes y piedras.

Para comparar, mira el agua a un lado del muelle y después debajo de los tablones. La oclusión de los faroles usa cajas alineadas con los ejes y produce sombra dura. Las huellas de contacto suavizan el apoyo. Los objetos móviles todavía quedan fuera de este sistema.

La pieza opcional `Historic Miscellaneous Stand Wood Old 05` de Quixel Megascans se incorpora con `ProjectSettings/LocalModels.json`. Se eligió GLB convertido de calidad media en Fab. La descarga fuente conserva sus mapas, y `Construcción para blender/Python/Entornos/prepare-static-glb.py` exporta una copia para el raster actual con color base. La fuente y la copia procesada se guardan en `Assets/Source/Fab/` y `Assets/Imported/Fab/`, excluidas de Git. Usa un permiso que cubra la integración en PlusD para cada asset externo.
