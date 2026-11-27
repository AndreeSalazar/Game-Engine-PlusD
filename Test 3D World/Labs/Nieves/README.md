# Nieves

Primer sector frío de Test 3D World. El valle de **512 × 512 m** usa el renderer compartido de PlusD. El perfil `terrain_surface: "snow"` mezcla nieve y roca según la pendiente y el relieve, y aplica luz directa continua para conservar volumen en las superficies claras. El perfil de atmósfera reduce contraste en el horizonte, y la terraza inicial apoya los escaneos locales sobre suelo nivelado.

```powershell
$project = '.\Test 3D World\Labs\Nieves'
& .\tools\plusd.ps1 -Offline -Run -Backend dx12 -Project $project
```

WASD desplaza la cámara, ↑/↓ cambia la altura, clic captura el ratón y Esc lo libera. Para inspeccionar normales y rugosidad, mira el talud de lado y observa el montón desde arriba. Para revisar profundidad atmosférica, compara esos dos planos con las laderas lejanas.

## Contenido Fab y Unreal Engine

| Ruta | Aplicación a PlusD |
| --- | --- |
| **Fab entrega GLB** | Descargar calidad media primero. Validar malla, escala, UV0 y mapas embebidos. Los dos primeros escaneos son [Snow Embankment](https://www.fab.com/listings/3d107ff1-74c8-47ae-82b5-c5e9e2146beb) y [Snow Pile](https://www.fab.com/listings/8e55612b-1f02-4262-aad4-f1a00dfa7c62). |
| **Fab entrega FBX, OBJ o texturas** | Importar en Blender, ajustar origen y escala en metros, reconstruir material metallic-roughness y exportar GLB. Validar normales lineales, color sRGB y rugosidad/metalicidad empaquetadas. |
| **Fab entrega un paquete para UE** | Para piezas estáticas cuya licencia permita el uso en PlusD, usar el exportador glTF de Unreal y preparar el GLB resultante. Materiales procedurales requieren horneado o reconstrucción. |
| **Blueprints, Niagara y paisajes de UE** | Recrear comportamiento y efectos en PlusD. Los recursos exportables de un paquete pueden aportar mallas, texturas y animaciones según el caso. |

La disponibilidad y la licencia se comprueban por adquisición. Fab Standard permite herramientas compatibles. Las adquisiciones antiguas de Quixel y los paquetes restringidos a Unreal siguen los términos que les correspondan. [Licencia de Fab](https://www.fab.com/eula?lang=en) · [Adquisiciones de Megascans](https://dev.epicgames.com/documentation/en-us/fab/purchasing-and-downloading-assets-in-fab) · [Formatos de Fab](https://dev.epicgames.com/documentation/fab/exporting-assets-from-fab-in-launcher) · [Exportador glTF de Unreal](https://dev.epicgames.com/documentation/en-us/unreal-engine/how-the-gltf-exporter-handles-unreal-engine-content)

Los originales se conservan en `Assets/Source/Fab/`, las copias preparadas en `Assets/Imported/Fab/` y los anclajes locales en `ProjectSettings/LocalModels.json`. El nivel base abre desde Git. Para preparar un GLB estático descargado, ejecutar desde la raíz con Blender instalado.

```powershell
& $blender --background --factory-startup --python-exit-code 1 --python tools/prepare-static-glb.py -- $source $destination --pbr
```

Para repetir las posiciones de esta prueba, guardar los GLB preparados como `SnowEmbankment.glb` y `SnowPile.glb` y usar `position: [-3.1, 10]` y `position: [4.4, 5]` en la lista `decorations` del manifest local. Cada entrada declara un `model` relativo a `Assets/Imported/Fab/` desde la raíz del proyecto. Los anclajes opcionales de contacto oscurecen el apoyo de los escaneos sobre el suelo.

La carpeta `No incluye/Documentos de Graficos` conserva la procedencia local y los candidatos de la biblioteca.

## Siguiente prueba a escala

Extender el valle conectando páginas deterministas de 32 m al streamer. El primer recorrido de **1 km** debe mantener el suelo disponible, conservar la nieve alineada en bordes y acotar memoria, tiempos de subida y p95. En el renderer, los futuros sectores deben suministrar un origen estable para la variación de superficie al cambiar de origen de cámara. Sombras de contacto, partículas de ventisca, huellas y acumulación dinámica requieren pruebas visuales y presupuestos propios. Una vez medido ese primer corredor, el [plan regional](../../../Primer%20Juegos%20de%20Prueba%20Shooter/README.md#escala-y-recorrido) define los saltos a distrito y región.
