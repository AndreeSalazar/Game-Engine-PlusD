# Cabeza de Sasha

Esta carpeta contiene el constructor, la guía de medición y las reglas para revisar la cabeza independiente. [Inventario y lectura de la biblioteca](../../../../docs/Guia%20de%20Modelos%203D%20Triple%20A/Referencias/BIBLIOTECA_LOCAL.md)

## Qué se mide y por qué

| Región | Qué es y cómo se construye | Tamaño o control en esta revisión | Prueba visual |
| --- | --- | --- | --- |
| Bóveda y occipucio | Masa superior y posterior. Se ajusta por secciones para que frente, sien y nuca formen un volumen continuo. | Factor de profundidad posterior hasta 1,14 sobre la malla donante. El pelo de la lámina oculta el contorno óseo. | Perfil, espalda y tres cuartos con las curvas activadas. |
| Pómulo y mandíbula | El pómulo sostiene la transición de órbita a mejilla. La mandíbula cambia de dirección hacia el mentón y el cuello. | Reducción local de hasta 9 % antes de ponderar por posición. La forma usa una clave reversible. | La mejilla conserva volumen y el mentón sigue legible de perfil. |
| Órbita, globo y párpado | La órbita enmarca el globo. El párpado se revisa como borde apoyado sobre esa superficie. | Los globos toman la escala de la base estilizada y mantienen mallas propias. Su polo frontal aproxima el centro del iris. | Comprobar huecos, penetración y contorno en tres cuartos. Probar parpadeo al preparar el rig. |
| Nariz | El puente lleva a la punta. La base nasal y la punta son mediciones distintas. | Elevación local máxima de 5,5 mm antes de ponderar por posición. | Confirmar la proyección de la punta y la transición hacia el labio superior. |
| Labios | El cierre está entre los dos bordes de piel. La sonda acota el tramo que se hunde en la abertura. | Desplazamientos máximos de 9 mm hacia abajo y 2 mm hacia atrás, ponderados por zona. | Revisar arco, comisuras y cierre en arcilla. Probar apertura con rig. |
| Cuello | Une la cabeza con el torso y conserva una sección de unión identificable. | Corte a 1,348 m en la escala de trabajo de 1,67 m. La revisión conserva 48 aristas en el borde. | El bucle es continuo y el constructor deja sus vértices marcados. |

Son controles de **esta malla estilizada**. Los objetivos visibles, sus bandas y las proyecciones proceden de la [ficha de Sasha](../../../../docs/Guia%20de%20Modelos%203D%20Triple%20A/Dibujo%20Manga%20o%20Realistic/Sasha/cabeza.json). Los factores de escala, desplazamientos y ventana de la sonda viven en [forma-cabeza.json](../../../../docs/Guia%20de%20Modelos%203D%20Triple%20A/Dibujo%20Manga%20o%20Realistic/Sasha/forma-cabeza.json). Los libros orientan la estructura y el orden de revisión. El diseño de Kuvshinov fija el parecido.

## Secuencia de revisión

1. Mantén fijas las cámaras y compara frente, perfil, espalda y tres cuartos con luz neutra y en arcilla.
2. Corrige primero silueta y relación entre masas. Luego inspecciona el flujo de aristas alrededor de párpados y boca. Prueba cada ajuste por separado con la clave de forma de detalle.
3. Revisa las sondas sobre el dibujo y sobre la superficie. El cierre de labios debe quedar entre dos muestras de superficie anterior. Si la malla ya no permite delimitarlo, revisa la ventana y el borde real antes de usar el resultado.
4. Registra el cambio en la bitácora. Una medición dentro de banda permite revisar el parecido. La forma de párpados, nariz y boca en tres cuartos y su deformación requieren sus propias pruebas.

## Generar y comparar

Desde la raíz del proyecto, con Blender 5.3:

```powershell
$blender = 'C:\Program Files (x86)\Steam\steamapps\common\Blender\blender.exe'
$python = 'C:\Program Files (x86)\Steam\steamapps\common\Blender\5.3\python\bin\python.exe'
$head = 'Construcción para blender/Python/Personajes/head'
& $blender --background --factory-startup --python-exit-code 1 --threads 8 --python "$head/construir.py"
& $python "$head/guia.py" comparar 'docs/Guia de Modelos 3D Triple A/Salidas/Sasha/Cabeza/Revision 04/Mediciones.json'
```

El constructor guarda el .blend, cinco vistas, la superposición y el JSON de medición. Para conservar ediciones manuales, genera en otra carpeta con `-- --salida <ruta>`. El comparador devuelve 0 si todas las sondas quedan dentro de las bandas y 1 si alguna se sale.
