# Nieves: refugio habitable

Desde la raíz:

```powershell
.\tools\launchers\nieves\NievesRefugio.cmd
```

Apareces frente a la puerta. Usa el ratón para mirar, **WASD** para caminar
y **F** apuntando cerca de la **puerta**, el **baúl** o el **farol de la mesa**.
La puerta bloquea cerrada y no se cierra sobre el jugador. El baúl tiene
contenido y tapa móvil, y el farol afecta la luz de la habitación. La
litera, la estufa, los mapas y los suministros son decorado. El interior
es continuo con el mapa exterior y no requiere una carga de otro nivel.
Los estados duran durante la sesión, no se guardan al cerrar.

El mismo refugio también se puede visitar con `.\tools\launchers\nieves\NievesVentisca.cmd`;
en ese caso conservas el punto de aparición habitual.

## En Blender

El archivo `projects/Test 3D World/Labs/Nieves/Assets/Source/RefugioHabitable.blend`
tiene objetos separados y materiales empaquetados. Oculta la colección **02
Techo desmontable** mientras editas el mobiliario y vuelve a mostrarla
antes de exportar. El modelo anterior `Refugio.glb` no se sobrescribe.

Para reexportar una edición guardada, abre PowerShell en la raíz y ejecuta:

```powershell
$blender = 'C:\Program Files (x86)\Steam\steamapps\common\Blender\blender.exe'
$fuente = 'projects/Test 3D World/Labs/Nieves/Assets/Source/RefugioHabitable.blend'
& $blender --background $fuente --python-exit-code 2 --python 'Construcción para blender/Python/Entornos/make-winter-station.py' -- --exportar-refugio
```

El exportador escribe `Assets/Environment/RefugioHabitable.glb`. Puedes
mover el decorado visual, pero PlusD no importa automáticamente las
colisiones o bisagras al cambiar su posición. Para mover puerta, baúl,
mesa, litera o farol y conservar su función, ajusta también sus anclas en
`src/vulkan/nieves/refuge_room.rs` y, para la luz, `sondas.glsl`. Conserva
los nombres de material de las piezas móviles.

## Prueba reproducible

```powershell
pwsh -NoProfile -File tools/validation/nieves-world/nieves-interior.ps1
```

Esta prueba intenta entrar con la puerta cerrada, la abre, atraviesa las
escaleras y el umbral con la colisión activa, abre el baúl y apaga y
enciende el farol dentro. Guarda una captura renderizada en Vulkan nativo.
