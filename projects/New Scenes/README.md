# New Scenes

Copia esta carpeta para comenzar un proyecto PlusD desde una vista vacía. Cambia el nombre en `ProjectSettings/Project.json` y configura la escena en `Assets/Scenes/Empty.scene.json`.

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend dx12 -Project 'projects/New Scenes'
```

El modo `explore` usa los crates de ventana, cámara y render a través de `sandbox`. Tiene cámara libre e inicia con cero objetos. Para usar el terreno procedural actual, activa `"terrain": true` en la escena. Con terreno se pueden declarar agua, vegetación y decoraciones GLB con rutas relativas al proyecto. En esta versión `terrain: false` se reserva para una vista vacía.
