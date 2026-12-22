# Nieves: dos escaneos de Fab en la entrada

Para jugar con las copias locales ya preparadas:

```powershell
.\tools\launchers\nieves\NievesRefugioFab.cmd --forecast 17
```

La acumulación con roca queda a un lado de la escalera y tiene una caja de
colisión central. El montículo pequeño queda al otro lado y es decorativo.
Los muebles del interior, la puerta, el baúl y el farol conservan su estado
y comportamiento habitual. `NievesRefugio.cmd` sigue disponible sin los
escaneos.

## Conversión local reproducible

Descargas de [Rocky Snow Pile](https://www.fab.com/listings/256278dc-60c3-471c-b89e-4ff19377bfad)
y Snow Clump, de Quixel Megascans. Los archivos originales se dejan en
FabLibrary. No se añaden a Git ni los originales, ni las conversiones, ni el
manifiesto de posiciones; se guardan bajo `Assets/Imported/Fab` y
`ProjectSettings/LocalModels.json`, que ya son rutas locales ignoradas.
Consulta las condiciones del producto y el [resumen de la licencia de Fab](https://www.fab.com/eula)
antes de distribuir activos.

```powershell
$blender = 'C:\Program Files (x86)\Steam\steamapps\common\Blender\blender.exe'
$fab = Join-Path $env:LOCALAPPDATA 'com.epicgames.eglv2/FabLibrary'
$roca = Join-Path $fab 'Rocky Snow Pile-256278dc/rocky_snow_pile_xemjafmqx_high.glb'
$nieve = Join-Path $fab 'Snow Clump-7671b700/snow_clump_xe0nfaoqx_high.glb'
& $blender --background --factory-startup --python-exit-code 2 --python 'Construcción para blender/Python/Entornos/preparar-nieve-fab.py' -- $roca $nieve
pwsh -NoProfile -File tools/validation/nieves-world/nieves-fab-entrada.ps1
```

Las copias ajustadas a la entrada suman 5.399 triángulos y 6,83 MB en disco,
frente a 21.716 triángulos y 108,25 MB de las descargas originales. El
convertidor conserva tres mapas por recurso, limitados a 1024 y 512 píxeles
respectivamente antes de incorporarlos al atlas del motor. El test compara
la entrada con y sin Fab y verifica el recorrido interactivo interior.
