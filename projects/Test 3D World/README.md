# Test 3D World

## Level · Terreno calido

La [carta PBR](Labs/PBR/README.md) es un proyecto de prueba independiente para comparar madera, ladrillo, metal y una superficie lisa de referencia para vidrio.

Distrito de prueba de PlusD con 13 edificios sobre terreno de 512 × 512 m. Las casas, talleres, bloques de tres pisos y almacenes se apoyan en una terraza común. Una calle central y los cruces de grava enlazan las entradas. La casa de madera tiene ventanas rehundidas, alféizares y escalones de piedra. Sus edificios usan GLB originales con UV por escala, texturas incrustadas y mipmaps. Usa WASD para desplazarte, ↑/↓ para cambiar altura, clic para mirar y Esc para soltar el ratón. Los edificios son decorativos y todavía carecen de colisión e interiores.

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend dx12 -Project 'projects/Test 3D World'
```

Los modelos de arquitectura se regeneran con Blender en modo consola y `Construcción para blender/Python/Entornos/make-world-buildings.py`. La escena declara posiciones en metros y rutas relativas al proyecto.

En escenas de exploración, `grading` define una terraza opcional con límites X/Z, ancho de transición y rectángulos de camino. La malla, los anclajes y las consultas de suelo comparten el mismo perfil. Los caminos se mantienen cinco metros dentro del terreno nivelado y sus bordes compartidos forman un cruce continuo. La máscara de grava añade un borde irregular que se disipa hacia el pasto. `clearance` indica los semianchos X/Z donde cada decoración excluye vegetación.

El distrito usa el modo `explore`. Para crear otro proyecto con una vista vacía, copia la plantilla [New Scenes](../New%20Scenes/README.md).

La instalación local añade `Historic Miscellaneous Stand Wood Old 05` de Quixel Megascans. La configuración opcional `ProjectSettings/LocalModels.json` apunta a un GLB preparado con `Construcción para blender/Python/Entornos/prepare-static-glb.py --pbr`, que hornea las transformaciones y conserva color base, normales, rugosidad/metalicidad y oclusión. El archivo externo y la configuración se excluyen de Git. La escena base abre con los cuatro modelos originales.

El renderer usa el sombreador PBR para superficies con mapas de normales, rugosidad/metalicidad u oclusión. Los materiales que solo traen color conservan el sombreado estilizado. El importador espera imágenes PNG o JPEG incrustadas y UV0. El modo alfa de mezcla y los materiales especiales quedan pendientes.

## Level · Nieves

[Nieves](Labs/Nieves/README.md) es un proyecto independiente con un perfil invernal de terreno, atmósfera y rocas Megascans opcionales.

## Ampliación del mapa

El [Atlas Boreal](Labs/Atlas%20Boreal/README.md) es un visor procedural con una prueba de escala de 4.140 × 4.140 km. Conserva una ventana de páginas alrededor de la cámara.

El siguiente corte conecta las páginas de terreno de 32 m de `plusd-terrain` al plan de residencia M03b. Primero se debe cruzar un límite con el suelo siempre disponible y medir residentes, memoria y tiempo de cuadro p95. Después, los distritos pueden compartir el catálogo GLB y cargar posiciones sector por sector con un origen local. Un corredor de varios kilómetros sirve para probar cargas, cancelaciones y regresos una vez que la residencia esté conectada.
