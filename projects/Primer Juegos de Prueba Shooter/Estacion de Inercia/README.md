# Estación de Inercia

Primer nivel del [proyecto Shooter](../README.md). El vestíbulo desemboca en un patio industrial con una ruta central entre bloques y otra por la galería elevada de la derecha. A la izquierda, un foso delimitado y dos marcos de calibración preparan el recorrido de una carga.

## Ejecutar desde la raíz de PlusD

```powershell
$project = '.\projects\Primer Juegos de Prueba Shooter\Estacion de Inercia'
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
| [Generador](../../../tools/content/make-inertia-station.mjs) | Medidas y geometría en metros. Ejecutar `node tools/content/make-inertia-station.mjs` desde la raíz para regenerar el GLB. Node se usa para regenerar contenido. El motor carga el GLB versionado. |

## Atmósfera del patio

El perfil `atmosphere` de [Patio de calibración](Assets/Scenes/Patio%20de%20calibracion.scene.json) añade un tono frío al paisaje distante. PlusD evalúa el perfil en el raster existente, también para agua y reflejos planares. Las escenas sin el bloque emplean el perfil original del valle.

| Campo | Qué controla |
| --- | --- |
| `color` | Tinte en RGB lineal de 0 a 1. Se modula con la intensidad ambiental de la escena. |
| `distance` | Inicio y fin de la transición en metros desde la cámara, con al menos 1 m de diferencia. |
| `opacity` | Intensidad máxima de la mezcla, de 0 a 1. |
| `base_height` | Altura de referencia en metros del mundo. Por debajo se conserva la intensidad calculada por distancia. |
| `height_falloff` | Reducción exponencial por encima de la altura de referencia. Cero aplica la misma intensidad a toda altura. |

Para comparar, arranca en el vestíbulo y toma una captura antes de mover la cámara. Retira temporalmente el bloque `atmosphere`, vuelve a arrancar y compara los marcos cercanos y las montañas. Sube por la galería para comprobar la transición en altura. El ajuste es una perspectiva atmosférica analítica. La niebla volumétrica iluminada tiene su propio carril.

## Pruebas del patio

- [x] La escena abre desde su carpeta nueva y presenta el activo GLB a 1280 × 720 en DX12 y Vulkan con la RTX 3060. La regeneración conserva el SHA-256 del GLB.
- [x] La captura del usuario muestra el patio y ambos marcos en cámara libre.
- [ ] Recorrer manualmente vestíbulo, patio, galería y foso. Registrar controles, foco, redimensionado, minimizado y cierre por backend.
- [ ] Separar colisionadores y objetos dinámicos de la malla visual. Validar aterrizaje, escalones, esquinas y cajas rápidas en paso fijo.
- [ ] Encajar la batería en el receptor, abrir la salida y recuperar el estado al reiniciar.
- [ ] Observar y cruzar el primer par de portales con el jugador y con la batería. Repetir con salida ocupada y cámara pegada al marco.
