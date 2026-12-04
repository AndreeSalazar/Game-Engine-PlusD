# Kernel-GPU

Port del patrón de dibujo indirecto de TELAR 3D, revisión `cdc82ea`,
`crates/telar-kernel/src/coordinador.rs`. El paquete Cargo `plusd-kernel-gpu` `no_std` expone el
shader WGSL. `sandbox` compone la escena, el selector y el renderer.
`plusd-render` posee el dispositivo, los buffers y los pases de wgpu.

El selector recibe la cámara y los registros de las páginas del mesh
actual. Cada registro ocupa 64 bytes, con límites, errores, los tres
rangos de índices y el último LOD visible. La GPU prueba el frustum,
elige LOD con histéresis y emite un comando indexado de 20 bytes por
página. Las páginas descartadas escriben un comando vacío. Raster
consume el buffer indirecto en la misma cola y sin lecturas al host.
La selección vuelve a ejecutarse si cambia la vista o el mesh.

Atlas Boreal y Nieves activan el selector cuando el adaptador soporta
compute e indirectos. Para comparar con el selector CPU, definir
`$env:PLUSD_ATLAS_CPU = '1'` antes de arrancar. Para restaurar la selección
automática, ejecutar `Remove-Item Env:PLUSD_ATLAS_CPU`.

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend dx12 -Project 'projects/Test 3D World/Labs/Nieves'
```

La generación del terreno y la consulta de altura siguen en CPU. Los
registros y los argumentos de visibilidad se conservan en GPU durante
la ventana de páginas. La malla aún se vuelve a subir al cambiar esa
ventana. Los tiempos de arranque incluyen ese trabajo. Para comparar
coste entre rutas, medir frame time y tiempo GPU por pase durante el
mismo recorrido con el mismo backend, resolución y opciones.

## Visibilidad y residencia

**Kernel-GPU** vuelve a evaluar el frustum y el detalle con la cámara actual.
Conserva el último LOD de cada página para estabilizar la transición. En el
portal, el **streaming de sectores** prepara las dos ventanas de llegada en
un hilo de fondo y prioriza el próximo salto. Cada ventana se ancla al punto
de llegada exacto y conserva sus buffers de geometría. Al cruzar, el visor
activa esos buffers, cambia el origen y entrega la nueva cámara a Kernel-GPU.

La bitácora separa preparación, activación y envío del primer cuadro. El
tiempo desde la solicitud hasta ese envío se registra como
`PlusD portal frame submitted`. La primera solicitud puede esperar si el
destino todavía se está preparando. El movimiento fuera del radio cancela
esa solicitud. La predicción del siguiente sector durante exploración libre
y la subida incremental de páginas siguen pendientes.
