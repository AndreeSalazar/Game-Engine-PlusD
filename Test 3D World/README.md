# Test 3D World

Distrito de prueba de PlusD con 13 edificios sobre terreno de 512 × 512 m. Las casas, talleres, bloques de tres pisos y almacenes usan GLB originales con UV por escala y texturas incrustadas de madera, ladrillo y cubierta. Usa WASD para desplazarte, ↑/↓ para cambiar altura, clic para mirar y Esc para soltar el ratón. Los edificios son decorativos y todavía carecen de colisión e interiores.

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend dx12 -Project 'Test 3D World'
```

Los modelos de arquitectura se regeneran con Blender en modo consola y `tools/make-world-buildings.py`. La escena declara posiciones en metros y rutas relativas al proyecto.

El distrito usa el modo `explore`. Para crear otro proyecto con una vista vacía, copia la plantilla [New Scenes](../New%20Scenes/README.md).

La instalación local añade `Historic Miscellaneous Stand Wood Old 05` de Quixel Megascans. La configuración opcional `ProjectSettings/LocalModels.json` apunta a un GLB preparado con `tools/prepare-static-glb.py --pbr`, que hornea las transformaciones y conserva color base, normales, rugosidad/metalicidad y oclusión. El archivo externo y la configuración se excluyen de Git. La escena base abre con los cuatro modelos originales.

El renderer usa el sombreador PBR para superficies con mapas de normales, rugosidad/metalicidad u oclusión. Los materiales que solo traen color conservan el sombreado estilizado. El importador espera imágenes PNG o JPEG incrustadas y UV0. El modo alfa de mezcla y los materiales especiales quedan pendientes.

## Ampliación del mapa

El siguiente corte conecta las páginas de terreno de 32 m de `plusd-terrain` al plan de residencia M03b. Primero se debe cruzar un límite con el suelo siempre disponible y medir residentes, memoria y tiempo de cuadro p95. Después, los distritos pueden compartir el catálogo GLB y cargar posiciones sector por sector con un origen local. Un corredor de varios kilómetros sirve para probar cargas, cancelaciones y regresos una vez que la residencia esté conectada.
