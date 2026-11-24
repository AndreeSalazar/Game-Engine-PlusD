# Embarcadero PlusD

Sector de prueba original montado sobre el terreno, el agua y el ciclo jugable de PlusD. Desde el punto de inicio, sigue hacia el agua para ver el muelle modular. Las piezas de entorno son decorativas. El jugador se apoya en el terreno y la escena todavía no tiene colisión en tablas y postes.

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend dx12 -Project 'Embarcadero PlusD'
```

El proyecto trae `Assets/Environment/Dock.glb`, generado por `tools/make-dock.py` con Blender. Las decoraciones de la escena declaran una ruta GLB relativa y una posición horizontal en metros. PlusD calcula la altura del terreno en ese punto y valida las rutas. El límite actual es de 32 decoraciones por escena.

La pieza opcional `Historic Miscellaneous Stand Wood Old 05` de Quixel Megascans se incorpora con `ProjectSettings/LocalModels.json`. Se eligió GLB convertido de calidad media en Fab. La descarga fuente conserva sus mapas, y `tools/prepare-static-glb.py` exporta una copia para el raster actual con color base. La fuente y la copia procesada se guardan en `Assets/Source/Fab/` y `Assets/Imported/Fab/`, excluidas de Git. Usa un permiso que cubra la integración en PlusD para cada asset externo.
