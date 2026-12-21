# Femenina · Anime semirrealista

Este primer estudio toma la cabeza de la figura adulta realista CC0, conserva las UV y prepara siete claves de forma. La comparación usa un personaje genérico. Aún faltan pelo, expresiones y pruebas de deformación.

## Preparación

Descarga el [paquete CC0 indicado en Fuentes](../../../../../docs/Guia%20de%20Modelos%203D%20Triple%20A/Referencias/FUENTES.md) en `docs/Guia de Modelos 3D Triple A/Referencias/`. El importador comprueba su SHA-256. El perfil está calibrado para la base realista de 1,70 m de la versión 1.4.1. Las posiciones de la nariz, cuello y labios dependen de esa escala y esa malla.

Desde la raíz de PlusD, en PowerShell con Blender 5.3.1 instalado, ajusta la ruta de Blender si corresponde.

```powershell
$blender = 'C:\Program Files (x86)\Steam\steamapps\common\Blender\blender.exe'
$dir = 'Construcción para blender/Python/Femenina/Anime/Semirrealista'
$out = 'Construcción para blender/Salidas/Revision-02'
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

Base.png muestra los siete controles a cero. Anterior.png anula solo los cuatro de 0.2. Compara ambas con Tres cuartos.png y revisa Frente.png, Perfil.png y Espalda.png. La comprobación automática evalúa UV, seguimiento del control ocular, valores finitos y presupuesto en cuatro configuraciones. El cierre de párpados y la expresión requieren una prueba posterior con rig. Los materiales de piel son un estudio por vértice y el iris usa una proyección local para pose neutra.
