# Estación de Inercia

Primer nivel del [proyecto Shooter](../README.md). El vestíbulo desemboca en un patio industrial con una ruta central entre bloques y otra por la galería elevada de la derecha. A la izquierda, un foso delimitado y dos marcos de calibración preparan el recorrido de una carga.

## Ejecutar desde la raíz de PlusD

```powershell
$project = '.\Primer Juegos de Prueba Shooter\Estacion de Inercia'
& .\tools\plusd.ps1 -Offline -Run -Project $project -Backend dx12
# Ejecutar después de cerrar la ventana anterior.
& .\tools\plusd.ps1 -Offline -Run -Project $project -Backend vulkan
```

WASD mueve la cámara, las flechas cambian su altura, un clic captura el ratón y Esc lo libera. Este corte permite inspeccionar el espacio con cámara libre. Los marcos, la batería y el receptor son geometría de referencia. El controlador físico, la herramienta gravitatoria y el tránsito por portales están pendientes.

## Inventario y edición

| Archivo | Contenido y uso |
| --- | --- |
| [Project.json](ProjectSettings/Project.json) | Proyecto v1, resolución inicial, escena activa y resolución del mapa de sombras. |
| [Patio de calibración](Assets/Scenes/Patio%20de%20calibracion.scene.json) | Cámara inicial en X/Z, semilla, terraza y colocación del asset con luces locales. |
| [Station.glb](Assets/Environment/Station.glb) | Edificios, pavimento, escalera, barandas, marcos y dos objetos de calibración. Geometría original con factores PBR de bloqueo. |
| [Generador](../../tools/make-inertia-station.mjs) | Medidas y geometría en metros. Ejecutar `node tools/make-inertia-station.mjs` desde la raíz para regenerar el GLB. Node se usa para regenerar contenido. El motor carga el GLB versionado. |

## Pruebas del patio

- [x] La escena abre desde su carpeta nueva y presenta el activo GLB a 1280 × 720 en DX12 y Vulkan con la RTX 3060. La regeneración conserva el SHA-256 del GLB.
- [x] La captura del usuario muestra el patio y ambos marcos en cámara libre.
- [ ] Recorrer manualmente vestíbulo, patio, galería y foso. Registrar controles, foco, redimensionado, minimizado y cierre por backend.
- [ ] Separar colisionadores y objetos dinámicos de la malla visual. Validar aterrizaje, escalones, esquinas y cajas rápidas en paso fijo.
- [ ] Encajar la batería en el receptor, abrir la salida y recuperar el estado al reiniciar.
- [ ] Observar y cruzar el primer par de portales con el jugador y con la batería. Repetir con salida ocupada y cámara pegada al marco.
