# Fractura GLB en PlusD

El laboratorio de Nieves tiene dos rutas: el taller procedural original
y un muro importado. El muro parte de **un solo sólido GLB**, no de piezas
colocadas a mano. Vulkan nativo mueve sus fragmentos reales tras pulsar **R**.

## Probar en Nieves

Desde la raíz:

```powershell
.\tools\launchers\nieves\NievesVulkanFractura.cmd --fracture-wall
```

Camina hacia el muro a la derecha del refugio. **R** prueba la rotura al
apuntar, **P** empuja una pieza ya suelta, **B** repone el muro y **F8**
enciende la linterna. El sector de la torre tiene su propia copia y
conserva su estado en RAM al cambiar de sector y volver.

## Preparar otra variante

En `projects/Test 3D World/Labs/Nieves/Assets/Fracture/`:

- `Muro.glb`: fuente cerrada, de arcilla y con esquinas biseladas.
- `Muro.recipe.json`: versión, semilla, filas (2–6), columnas (2–8)
  y perfil (`brick`, `stone`, `wood` o `steel`).
- `Muro.baked.json`: fragmentos, polígonos exteriores e interiores,
  volumen para el cálculo de masa, cajas de colisión, anclajes y uniones.

```powershell
$dir = 'projects/Test 3D World/Labs/Nieves/Assets/Fracture'
cargo run --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan -- --cook-fracture "$dir/Muro.glb" "$dir/Muro.recipe.json" "$dir/Muro.nuevo.json"
```

El comando no sobrescribe archivos. La ruta fija
`--fracture-wall-baked` carga `Muro.baked.json`. La ruta habitual
`--fracture-wall` usa el GLB y la receta directamente: consulta la
[fractura por semillas](NIEVES-PROCEDURAL.md).
La herramienta resuelve la pose estática y corta las caras del GLB con
planos alineados a los ejes. Las filas quedan desfasadas por la semilla.
Valida el cierre de las piezas y comprueba que el volumen total se
conserva. El GLB no vuelve a abrirse al golpear. La ruta fija solo libera piezas;
la procedural también puede [cortar una malla ya cargada](NIEVES-CORTE-EN-VIVO.md).
La GPU recibe la geometría y las poses; la CPU comprueba uniones y
colisiones con el terreno, el jugador y otras piezas.

Los perfiles de `ProjectSettings/FractureMaterials.json` controlan
cohesión, densidad y color del corte en esta ruta. En la [vista de impacto](NIEVES-IMPACTO.md), `depth` y `cuts`
también crean la variante visual de las piezas ya sueltas, sin cambiar
el GLB horneado ni sus colisiones. `chip_at` solo se usa en el taller
procedural. El perfil acero es una variante
de prueba del motor, no una simulación de deformación metálica.

## Límites de esta versión

Un sólido convexo y opaco, de una primitiva y color plano, con normales,
sin texturas ni animación. No hay corte general de edificios cóncavos,
rotación ni colisión por triángulo. Las cajas son conservadoras para
los biseles. La Regla de Ojos sigue en el taller procedural: esta ruta
usa recorte por cámara y profundidad normales, no el filtro de cajas.

Verificación reproducible: `pwsh -NoProfile -File tools/validation/nieves-physics/nieves-wall.ps1`.
