# Femenina · Anime semirrealista

Este primer estudio toma la cabeza de la figura adulta realista CC0, conserva las UV y prepara tres claves de forma. La comparación usa un personaje genérico. Aún faltan pelo, expresiones y pruebas de deformación.

## Preparación

Descarga el [paquete CC0 indicado en Fuentes](../../../../../docs/Guia%20de%20Modelos%203D%20Triple%20A/Referencias/FUENTES.md) en `docs/Guia de Modelos 3D Triple A/Referencias/`. El importador comprueba su SHA-256. El perfil está calibrado para la base realista de 1,70 m de la versión 1.4.1. Las posiciones de la nariz, cuello y labios dependen de esa escala y esa malla.

Desde la raíz de PlusD, en PowerShell con Blender 5.3.1 instalado, ajusta la ruta de Blender si corresponde.

```powershell
$blender = 'C:\Program Files (x86)\Steam\steamapps\common\Blender\blender.exe'
$dir = 'Construcción para blender/Python/Femenina/Anime/Semirrealista'
$out = 'Construcción para blender/Salidas/Revision-01'
& $blender --background --factory-startup --python-exit-code 1 --python "$dir/construir.py" -- --salida $out
& $blender --background --factory-startup --disable-autoexec "$out/Estudio.blend" --python-exit-code 1 --python "$dir/verificar.py"
```

Usa otra carpeta al repetir. Añade `--sin-render` al primer comando para construir únicamente el archivo editable.

## Revisión

En el objeto **Cabeza**, abre Datos de malla → Claves de forma. Los tres valores de [perfil.json](perfil.json) van de 0 a 1.

| Control | Efecto | Qué comprobar |
| --- | --- | --- |
| ojos | Ajusta apertura e inclinación y mueve globos y delineado con el mismo control. | Evitar que el globo atraviese el párpado en tres cuartos. |
| nariz | Reduce ancho y proyección del extremo nasal. | Conservar el plano inferior en el perfil. |
| mandibula | Afina la zona inferior del rostro. | Revisar el mentón y la transición hacia el cuello. |

Compara Base.png con Tres cuartos.png, después Frente.png, Perfil.png y Espalda.png. La comprobación automática evalúa UV, seguimiento del control ocular, valores finitos y presupuesto en tres posiciones. El cierre de párpados y la expresión requieren una prueba posterior con rig. Los materiales de piel son un estudio por vértice y el iris usa una proyección local para pose neutra.
