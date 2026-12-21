# Guía de Modelos 3D Triple A

Herramientas de Python para crear, revisar y documentar personajes en Blender antes de integrarlos en PlusD. Abre [AGENTS.md](AGENTS.md) para retomar el trabajo con otro asistente.

| Carpeta | Qué contiene |
| --- | --- |
| [Femenina/Anime](Femenina/Anime/perfil.json) | Malla estilizada CC0 y escala para estudiar el diseño anime. |
| [Femenina/Hiperrealista](Femenina/Hiperrealista/perfil.json) | Base realista CC0 para estudiar anatomía y preparar una escultura de detalle. |
| [Femenina/Glamur adulto](Femenina/Glamur%20adulto/perfil.json) | Base realista con ajuste reversible de cintura y cadera, para una dirección de moda adulta. |
| [Python](../../Construcción%20para%20blender/Python/Personajes/preparar.py) | Importación de cuerpo y ojos, normalización, variantes editables, iluminación y cámaras. El generador anterior se conserva en `Construcción para blender/Python/Personajes/Historico/`. |
| [Referencias](Referencias/FUENTES.md) | Descargas, licencias, sumas SHA-256 y láminas anatómicas. |
| [Dibujo Manga o Realistic](Dibujo%20Manga%20o%20Realistic/README.md) | Model sheets, fuentes visuales y datos para trasladar un personaje de 2D a Blender. |
| `Salidas/` | Un .blend por variante y renders de frente, perfil, espalda y rostro. |

El [nuevo estudio semirrealista](../../Construcción%20para%20blender/Python/Femenina/Anime/Semirrealista/README.md) tiene su propio perfil y genera una cabeza en lugar de una figura completa.

## Preparar los estudios

1. Descarga el ZIP oficial a `Referencias/` con el nombre exacto de la ficha. El script verifica su SHA-256 y extrae el .blend de la biblioteca. [Fuentes y descarga](Referencias/FUENTES.md)
2. Desde la raíz del workspace ejecuta el comando. Ajusta la ruta del ejecutable si Blender está en otra ubicación.

```powershell
$blender = 'C:\Program Files (x86)\Steam\steamapps\common\Blender\blender.exe'
& $blender --background --factory-startup --python-exit-code 1 --threads 8 --python '.\Construcción para blender\Python\Personajes\preparar.py'
```

Para generar una sola variante, añade `-- --perfil Anime`. Añade `--sin-render` después de `--` para generar solo el .blend. `--salidas <ruta>` permite generar una copia de comparación. El comando reemplaza las salidas generadas en la ruta elegida.

Para verificar la escala, las UV y las cuatro vistas tras reabrir el archivo:

```powershell
& $blender --background '.\docs\Guia de Modelos 3D Triple A\Salidas\Anime\Estudio.blend' --python-exit-code 1 --python '.\Construcción para blender\Python\Personajes\verificar.py'
```

## Revisar y avanzar

1. **Anatomía.** Fijar silueta y referencias óseas con las vistas ortográficas. Revisar articulaciones de cerca y comprobar el apoyo de los pies. [Guía anatómica](Referencias/ANATOMIA.md)
2. **Dirección visual.** Fijar un rostro adulto y una identidad por variante. Para anime, revisar ojos, línea mandibular y planos simplificados. Para hiperrealismo, revisar párpados, oreja, manos y asimetría antes del microdetalle. Para glamur adulto, ajustar la silueta en pose neutra y diseñar ropa e iluminación después.
3. **Preparación para juego.** Probar poses con el rig, comprobar silueta y deformación, y comparar un encuadre de Blender con PlusD. El importador actual acepta color base y recorte alfa. Los mapas de normales y rugosidad quedan para el carril de materiales.

Los archivos generados son bases de estudio en arcilla. El trabajo de escultura final, pelo, ropa, mapas de detalle, rig y exportación a PlusD empieza a partir de la variante aprobada.
