# Nieves: pasado el bosque, un refugio encendido

La pasada exterior está activa por defecto en Nieves Vulkan nativo:

```powershell
.\tools\launchers\nieves\NievesNieveProfunda.cmd
```

- **Abetos:** el bosque mantiene las mismas instancias y los mismos triángulos por árbol. Una elección determinista por posición da copas anchas, estrechas o vencidas por el viento. Se corrigen las normales junto con la forma; la base del tronco queda donde estaba y las ramas conservan su oscilación.
- **Techo:** el modelo original sigue disponible. En el modo pulido se sustituye su pieza de nieve por una cubierta continua, con lomo redondeado, más espesor a sotavento, acumulación alrededor de la chimenea y alero irregular. Usa un material de polvo con grano en coordenadas del mundo, no el relieve repetido de la chapa. Es geometría estática: el clima modula el material, no agrega peso.
- **Ventanas:** el vidrio es opaco esmerilado con brillo cálido. Dos luces exteriores cortas aproximan la luz que sale de las ventanas y alcanzan la nieve; el refugio sigue bloqueando la luz hacia atrás. Esto no agrega ray tracing. El [modo habitable](NIEVES-INTERIOR.md) añade el interior y sus interacciones.

- **Fachada:** el [alerce aserrado](NIEVES-MADERA.md) varía la veta y el tono según la tabla, sin reutilizar las bandas del atlas de props.

## Comparación reproducible

```powershell
pwsh -NoProfile -File tools/validation/nieves-world/nieves-refugio-arte.ps1
```

Misma cámara, clima y exposición en tres capturas: acabado anterior (`--refuge-classic`), acabado nuevo y acabado nuevo sin las dos luces de ventana (`--refuge-no-window-light`). El último control aísla el efecto sobre la nieve. En la RTX 3060 a 1600 × 900 el cielo de control no cambió y 10.832 de las 18.056 muestras bajo el refugio se volvieron más cálidas por la luz de las ventanas.

El proyecto conserva los modelos GLB y colisiones anteriores para `--look original`. No necesita Blender, Fab ni assets nuevos para ejecutar el acabado.
