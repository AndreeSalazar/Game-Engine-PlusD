# Sombras del farol de Nieves

La oclusión ambiental de pantalla a escala de 1,15 m repetía perfiles de
cajas, patas y estantes. Se veía incluso con el farol apagado. En el interior
se conserva una oclusión ambiental corta y suave (7,5 cm), sin el rebote
de pantalla de alcance amplio; la transición usa los límites del refugio.
El exterior mantiene su composición anterior.

La luz del farol nace en el vidrio. La tapa, el pie, la mesa, la taza y
la estantería usan proxies locales derivados de `Construcción para blender/Python/Entornos/make-winter-station.py`.
Una prueba rayo-caja suave por proxy controla solo la luz directa; el
relleno cálido permanece. No requiere nueva textura, mapa de sombras,
ni pase de Vulkan. Si cambia el mobiliario, actualizar los límites del shader
`refuge-lamp.glsl` o trasladarlos a datos del modelo si crece el número de luces.

Validación: `pwsh -File tools/validation/nieves-world/nieves-refuge-lamp.ps1`.
Tres capturas reproducibles (encendido, apagado y lateral). La comparación
enciende el farol sin mover la cámara y comprueba que ilumina más el hueco
entre latas que su sombra, y que no ilumina de lleno debajo de la mesa.
