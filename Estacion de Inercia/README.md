# Estación de Inercia

Escena original de prueba para PlusD. El vestíbulo desemboca en un patio industrial con una ruta central entre bloques y otra por la galería elevada de la derecha. A la izquierda, un foso delimitado y dos marcos de calibración preparan el recorrido de una carga.

```powershell
& .\tools\plusd.ps1 -Offline -Run -Project 'Estacion de Inercia'
```

WASD mueve la cámara, las flechas cambian su altura, un clic captura el ratón y Esc lo libera. Este corte permite inspeccionar el espacio con cámara libre. Los marcos, la batería y el receptor son geometría de referencia. El controlador físico, la herramienta gravitatoria y el tránsito por portales están pendientes.

`Station.glb` es geometría original reproducible con `node tools/make-inertia-station.mjs` desde la raíz. La escena carga el GLB versionado directamente. Sus colores y factores PBR son de bloqueo inicial.
