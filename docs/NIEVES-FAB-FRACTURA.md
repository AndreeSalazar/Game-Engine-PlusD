# Nieves: fractura local de un escaneo de Fab

En la raíz de PlusD:

```powershell
.\tools\launchers\nieves\NievesRocaFab.cmd --forecast 17
```

Acércate a la roca grande a la izquierda de la escalera, apunta y pulsa **R**.
**B** recompone la roca; vuelve a romperla para probar otra geometría. La roca
original no se modifica. El modo normal (`NievesRefugioFab.cmd`) sigue usando la
decoración estática. El laboratorio coexiste con el refugio y sus interacciones,
pero no con otro laboratorio de fractura que use el mismo paquete de poses.

## Lo que convierte el escaneo en procedural

- El GLB es una superficie abierta con albedo, no un volumen con materiales
  separados. La costra se estima con el albedo lineal y la orientación de la
  superficie. No se interpreta la luz de la escena como nieve ni se precisa
  otra textura. Las caras exteriores conservan sus UV y mapa de materiales.
  Un perfil pequeño toma dos tonos representativos de la roca por percentil de
  área y el tono medio de la nieve. Los cortes mezclan esos tonos y usan
  el grano y los poros procedurales del material mineral de Vulkan; no se
  necesita una textura adicional ni rellenar el corte con la fotografía.
- El rayo alcanza la malla real en un radio de 4,5 m. El impacto genera hasta
  quince celdas en XZ, con semillas más juntas cerca del golpe. Sus fronteras
  recortan triángulos e interpolan UV y normales. Las caras de corte reconstruyen
  visualmente el interior con un material mineral; no son mediciones del
  escaneo. Una celda central conserva el núcleo.
- La costra de nieve se desprende con menos energía y se disipa en un soplo.
  Las piezas de roca conservan su posición tras asentarse. Una misma semilla y
  un mismo impacto reproducen el corte; después de B, otro R usa otra semilla.
- Rust prepara la malla una vez por impacto. Vulkan reutiliza el atlas y
  transforma los fragmentos a partir de un paquete pequeño de poses. Alcanzado
  el reposo, se deja de actualizar dicho paquete. Al cruzar el portal se oculta
  la malla, y al volver se conserva la rotura de la sesión. No hay guardado a
  disco, simulación de cuerpos rígidos entre fragmentos ni colisión individual:
  el núcleo conserva el proxy fijo que ya tenía la decoración.

El GLB convertido sigue en el directorio local ignorado de Fab. El único
requisito es la preparación de `EntradaRocaFab.glb` que figura en
[NIEVES-FAB-ENTRADA.md](NIEVES-FAB-ENTRADA.md). No se redistribuyen datos de Fab.

## Validación

```powershell
.\tools\validation\nieves-physics\nieves-fab-fracture.ps1
```

Captura intacta y dos cortes a cámara fija en Vulkan nativo con validación.
Compara las firmas geométricas de dos semillas y exige repetir exactamente la
firma del primer corte. El reporte separa área estimada de nieve, piezas
movidas, triángulos y tiempo de generación CPU, sin incluir la subida a GPU.
