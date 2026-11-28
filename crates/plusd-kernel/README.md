# plusd-kernel

Port del patrón de dibujo indirecto de TELAR 3D, revisión `cdc82ea`,
`crates/telar-kernel/src/coordinador.rs`. Este crate `no_std` expone el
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
.\tools\plusd.ps1 -Offline -Run -Backend dx12 -Project 'Test 3D World/Labs/Nieves'
```

La generación del terreno y la consulta de altura siguen en CPU. Los
registros y los argumentos de visibilidad se conservan en GPU durante
la ventana de páginas. La malla aún se vuelve a subir al cambiar esa
ventana. Los tiempos de arranque incluyen ese trabajo. Para comparar
coste entre rutas, medir frame time y tiempo GPU por pase durante el
mismo recorrido con el mismo backend, resolución y opciones.
