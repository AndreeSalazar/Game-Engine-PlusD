# Fractura detallada por materiales

En el taller, **R** deja dos resultados distintos. Una unión que se rompe
puede soltar una pieza intacta; un impacto que supera además su umbral
de astillado le quita esquinas o cuñas y expone caras interiores. Esas
caras son **geometría cerrada con normales propias**, no manchas de color
sobre la caja. Se ven mejor desde un lado o con **F8**. **P** sólo empuja.

| Material | Geometría del primer corte | Reacción visual |
| --- | --- | --- |
| Ladrillo | Esquinas y cuñas oblicuas | Interior de arcilla, polvo cálido |
| Piedra | Más cortes y facetas | Interior gris claro, polvo mineral |
| Madera | Corte alargado a lo largo de la pieza | Interior de veta clara, fibras |
| Acero | Conserva su forma en este corte | Sin polvo mineral; falta deformación plástica |

## Datos editables sin recompilar

En `projects/Test 3D World/Labs/Nieves/ProjectSettings/FractureMaterials.json`
cada material separa la **densidad efectiva**, **cohesión**, **umbral de
astillado**, **número y profundidad de cortes** y **color interior
lineal**. El grafo también lee multiplicadores de **mortero**, **asiento
de piedra** y **fijación**. No se guardan estos parámetros en una tabla
de sombreado. Reiniciar Nieves vuelve a leerlos. El archivo tiene
`version: 1`, no acepta campos desconocidos ni rangos fuera de límites.
No es una calibración de materiales reales.

## Alcance y verificación

```powershell
.\tools\launchers\nieves\NievesVulkanFractura.cmd
pwsh -NoProfile -File .\tools\validation\nieves-physics\nieves-cuts.ps1
```

La malla de cada pieza astillada se deriva de sus propias dimensiones y
semilla. Regla de Ojos retira la caja visual anterior y ya no la cuenta
como oclusor; el volumen de colisión sigue siendo la caja conservadora.
Las cuñas visuales no se convierten aún en cuerpos rígidos separados.
El script compara el mismo impacto contra `--fracture-boxes`, sin polvo
en ambos. Repite el paseo y comprueba que la pared y los escombros
siguen teniendo colisión.

El camino para generalizarlo no es prometer un reemplazo completo de
Houdini: es añadir un preparador de GLB cerrados que produzca piezas
convexas, caras internas, proxies y uniones explícitas; después publicar
variantes a partir de un catálogo con presupuestos. Un GLB abierto o
una fachada sin espesor todavía necesita un proxy o una receta manual.
El acero requiere deformación, no reciclar el shader de ladrillo.

## Resultado en Nieves

El golpe de referencia desprendió **17 piezas** y dejó **14 astilladas**.
La GPU excluyó las 84 caras de caja correspondientes a esas 14 piezas
del pase principal y dibujó sus mallas cortadas. Sin polvo, las capturas
del mismo encuadre difirieron en 5.862 muestras del área comparada.
El paseo registró los mismos 3.180 contactos que el banco de física
anterior y cruzó la abertura. Vulkan pasó con comprobación de
sincronización en la RTX 3060, a 1600×900.

Capturas y datos de prueba:
`No incluye/Evidencia/Nieves-ash/2026-12-18/fractura-detallada/`.
