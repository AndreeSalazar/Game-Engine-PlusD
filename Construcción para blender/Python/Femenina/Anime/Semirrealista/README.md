# Femenina · Anime semirrealista

Este estudio toma la cabeza de la figura adulta realista CC0, conserva las UV y separa siete ajustes de proporciones de seis canales animados. La comparación usa un personaje genérico sin cabello.

## Preparación

Descarga el [paquete CC0 indicado en Fuentes](../../../../../docs/Guia%20de%20Modelos%203D%20Triple%20A/Referencias/FUENTES.md) en `docs/Guia de Modelos 3D Triple A/Referencias/`. El importador comprueba su SHA-256. El perfil está calibrado para la base realista de 1,70 m de la versión 1.4.1. Las posiciones de la nariz, cuello y labios dependen de esa escala y esa malla.

Desde la raíz de PlusD, en PowerShell con Blender 5.3.1 instalado, ajusta la ruta de Blender si corresponde.

```powershell
$blender = 'C:\Program Files (x86)\Steam\steamapps\common\Blender\blender.exe'
$dir = 'Construcción para blender/Python/Femenina/Anime/Semirrealista'
$out = 'Construcción para blender/Salidas/Revision-03'
& $blender --background --factory-startup --python-exit-code 1 --python "$dir/construir.py" -- --salida $out
& $blender --background --factory-startup --disable-autoexec "$out/Estudio.blend" --python-exit-code 1 --python "$dir/verificar.py"
```

Usa otra carpeta al repetir. Añade `--sin-render` al primer comando para construir únicamente el archivo editable.

Para reutilizar ajustes, copia el perfil generado, cambia sus valores y añade `--perfil <ruta>` tras `--`. El directorio de destino debe estar vacío. El archivo de Blender conserva la versión y una copia del perfil.

Pruebas sin Blender desde la raíz con `python -B "Construcción para blender/Python/Femenina/Anime/Semirrealista/test_rasgos.py"`. Consulta el [plan por versiones](../../../PLAN.md).

## Revisión

En el objeto **Cabeza**, abre Datos de malla → Claves de forma. Los siete valores de [perfil.json](perfil.json) van de 0 a 1.

| Control | Efecto | Qué comprobar |
| --- | --- | --- |
| ojos | Ajusta apertura e inclinación y mueve globos y delineado con el mismo control. | Evitar que el globo atraviese el párpado en tres cuartos. |
| nariz | Reduce ancho y proyección del extremo nasal. | Conservar el plano inferior en el perfil. |
| mandibula | Afina la zona inferior del rostro. | Revisar el mentón y la transición hacia el cuello. |
| pomulos | Proyecta y eleva las mejillas. | Revisar la transición al párpado inferior. |
| menton | Acorta y afina el mentón. | Revisar el perfil. |
| labios | Acerca los bordes en reposo. | Revisar la línea labial. |
| comisuras | Eleva los extremos de la boca. | Comprobar el gesto. |

## Actuación 0.3

Abre **Estudio.blend**. La cámara muestra la sonrisa del fotograma 72. Pulsa Mayús + Flecha izquierda para volver al inicio y Espacio para reproducir. Usa la vista previa de materiales o el render para ver el iris. El modo sólido oculta su movimiento.

En **Interpretación → Propiedades del objeto → Propiedades personalizadas**, edita `horizontal` y `vertical` en radianes, y `parpadeo`, `atencion`, `sorpresa` y `sonrisa` entre 0 y 1. Inserta claves con I sobre el campo. [actuacion.py](actuacion.py) guarda la secuencia en Blender mediante curvas y controladores nativos. Los dos ojos comparten una proyección de iris que gira en el material. Los párpados y el delineado cambian de forma en la geometría.

| Fotogramas | Qué revisar |
| --- | --- |
| 1 y 96 | Misma pose de reposo. |
| 18 | Mirada lateral con cejas concentradas. |
| 24–25 y 78–79 | Cierre completo, primero en transición y después con sonrisa. |
| 35 y 52 | Sorpresa con la boca entreabierta y mirada hacia abajo, respectivamente. |
| 72 | Sonrisa con mejillas elevadas. |

Compara **Anterior.png** con **Tres cuartos.png** y **Antes-frente.png** con **Frente.png**. Cada par conserva el perfil, la luz y el encuadre de 0.2. La vista final combina el cambio de material con el gesto del fotograma 72.

Para producir el vídeo desde el archivo guardado, con FFmpeg disponible en el PATH, ejecuta lo siguiente en la misma sesión de PowerShell.

```powershell
& $blender --background --factory-startup --disable-autoexec "$out/Estudio.blend" -a
ffmpeg -framerate 24 -start_number 1 -i "$out/Secuencia/%04d.png" -c:v libx264 -pix_fmt yuv420p -crf 16 -movflags +faststart "$out/Actuacion.mp4"
```

La verificación comprueba UV, valores finitos, seguimiento ocular y presupuesto en cuatro configuraciones. Para el perfil guardado comprueba los canales en las poses clave, muestrea la visibilidad de cada globo con rayos frontales cada 0,5 mm y compara la malla inicial con la final. La prueba de cierre se calibra al construir el perfil. Si cambias las proporciones de los ojos, regenera el estudio y revisa también los fotogramas intermedios de lado. La prueba frontal no descarta intersecciones internas ni evalúa la naturalidad de los gestos.
