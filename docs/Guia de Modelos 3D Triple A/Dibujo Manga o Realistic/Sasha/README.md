# Sasha Yakovleva

## Próximo corte · Cabeza en arcilla

La [ficha de cabeza](cabeza.json) registra los hitos de frente y perfil. Son observaciones del dibujo con tolerancia por eje. El retrato previo sirve como estudio de capas. La aprobación anatómica empieza con el cráneo, la mandíbula y el cuello, seguida de ojos y párpados, nariz y boca. Se revisa en arcilla con las cámaras bloqueadas antes de añadir pelo y materiales.

Desde la raíz, con Python 3 (puedes usar el intérprete incluido con Blender):

```powershell
$python = 'C:\Program Files (x86)\Steam\steamapps\common\Blender\5.3\python\bin\python.exe'
$guia = 'Construcción para blender/Python/Personajes/head/guia.py'
& $python $guia generar
& $python $guia comparar '<archivo-de-mediciones.json>'
```

La hoja SVG se guarda en `Salidas/Sasha/Cabeza/`. El comparador espera un objeto por vista con los mismos identificadores de `hitos` y valores `[x, y]` en píxeles de la lámina completa. Los números salen de proyectar o marcar la malla en una vista alineada. El programa devuelve 0 si todos quedan dentro de la banda y 1 si alguno queda fuera. El parecido se revisa también en tres cuartos. La lámina cubre parte del cráneo con el pelo, por lo que el volumen oculto se valida como decisión de modelado.

Para el próximo constructor, la posición en la lámina es `x = eje_x + u / escala` y `y = suelo_y - z / escala`, con `escala = altura_trabajo_m / (suelo_y - coronilla_y)`. En frente, `u` es el eje X de Blender. En el perfil izquierdo, `u` es −Y. Conserva el encuadre al comparar revisiones y documenta diferencias de pose y perspectiva. Estos hitos registran medidas observables de dos dibujos. La superposición de contornos y la revisión de la malla en arcilla siguen siendo necesarias.

### Generar la cabeza independiente

```powershell
$blender = 'C:\Program Files (x86)\Steam\steamapps\common\Blender\blender.exe'
& $blender --background --factory-startup --python-exit-code 1 --threads 8 --python 'Construcción para blender/Python/Personajes/head/construir.py'
```

El constructor reutiliza la topología estilizada CC0 y entrega una malla continua de cabeza y cuello, dos globos oculares y ocho curvas Bézier de revisión. El grupo `Unión al cuello` identifica el borde abierto a 1,348 m en el sistema de coordenadas del personaje. Activa la visibilidad de las curvas desde el Outliner. Para verlas en un render usa también el icono de cámara o abre `Curvas.png`.

[forma-cabeza.json](forma-cabeza.json) guarda por sección la altura de origen, la altura resultante y los factores de ancho, profundidad anterior y posterior. Ajusta la bóveda y el occipucio por separado de la cara. Las curvas muestran secciones de la superficie resultante. Los cambios a la malla pasan por la clave de forma o por las secciones del constructor.

El comando guarda el .blend, las vistas en arcilla, `Comparacion.svg` y `Mediciones.json`. Usa `-- --salida <carpeta nueva>` para otra revisión. `Mediciones.json` guarda aproximaciones obtenidas de la malla evaluada y del punto frontal de los globos neutros. Comprueba las sondas de nariz y labios en la superposición cuando cambie la forma. El comparador mide el encuadre, y la revisión de anatomía y parecido se hace con el perfil y los tres cuartos.

Consulta [las reglas de anatomía y tamaño](../../../../Construcción%20para%20blender/Python/Personajes/head/README.md) antes de ajustar una región.

## Referencias que definen el estudio

| Fuente | Qué resuelve | Copia local |
| --- | --- | --- |
| Lámina de Ilya Kuvshinov | Silueta y ropa de frente, perfil y espalda. | `cuerpo-oficial.webp`. [Portafolio del diseñador](https://www.ilyakuvshinov.com/animation/2022) |
| Expresiones y supervisión de Kuvshinov | Perfil de nariz y mandíbula, cortes del flequillo, marcas faciales, ojos e implante de cabeza. Incluye una toma de espalda en movimiento. | `rostro-oficial.webp` y `animacion-01.webp` a `animacion-03.webp`. [Portafolio del diseñador](https://www.ilyakuvshinov.com/animation/2022) |
| Diseño publicado en ArtStation | Referencia adicional para los ángulos con visor, vestido y manos. | Enlace al [diseño de personaje](https://kuvshinov_ilya.artstation.com/projects/ArY0xX). |
| Pin aportado | Retrato 3D en tres cuartos. Sirve para estudiar volumen, pelo, microtextura de la chaqueta y brillo del traje. El HTML público enlaza a la obra de ArtStation. | `pin-sasha.jpg`. [Pinterest](https://www.pinterest.com/pin/299348706498012510/) · [Obra enlazada](https://www.artstation.com/artwork/DvKJwR) |
| Captura aportada | Expresión, contorno del flequillo, reflejos coloreados y contraste del rostro. Autoría de esa copia sin verificar. | `adjunto-sasha.png`. |
| Video publicado por Netflix | Comprueba las formas en movimiento y los cambios de color por iluminación. | Enlace a [Let You Down](https://www.youtube.com/watch?v=BnnbP7pCIvQ). |

Las siete imágenes de consulta viven en `Referencias locales/`. El diseño y las ilustraciones tienen derechos reservados. El paquete anatómico de Blender Studio se conserva aparte como base CC0. [Licencias y procedencia](../../Referencias/FUENTES.md)

Si reconstruyes las salidas desde otro checkout, recupera las dos láminas exactas de [cuerpo](https://images.squarespace-cdn.com/content/v1/6829a5e087a2602432c6e414/e5b7ec11-1f77-42c2-9e15-e7bf21595838/00SashaJacket-1.jpg?format=1500w) y [rostro](https://images.squarespace-cdn.com/content/v1/6829a5e087a2602432c6e414/f32a05ec-7228-4e1e-b22a-b970ab2c2c92/04SashaEmotions.jpg?format=1500w) en `Referencias locales/`. El CDN sirvió WebP pese al nombre de la URL. Verifica los hashes de `sasha.json` antes de reutilizar las coordenadas. Si el servidor devuelve otra versión, vuelve a medir y verificar la ficha.

## Qué llevar al modelado

- **Pelo.** Bob negro de masa redondeada, flequillo recto con puntas irregulares, mechones laterales que cierran cerca del pómulo y la mandíbula y nuca con mechones cortos. Prueba la silueta en gris de frente, perfil y espalda antes de construir reflejos.
- **Cara.** Párpado superior angular, iris cian con matiz violeta en la animación, nariz pequeña con profundidad visible de perfil, mentón estrecho y marcas oscuras bajo los ojos. Trabaja los implantes como capas editables y revisa su posición desde tres cuartos.
- **Ropa.** Chaqueta rosa corta, cuello alto, paneles claros en manga y espalda, puños, parche circular, traje oscuro con líneas violetas, correas fucsia y calzado rosa con suela clara. Modela en piezas para poder comprobar el grosor de cuello y puños. El bolsillo lateral y los detalles de rodilla se leen en la lámina de cuerpo.
- **Materiales.** La luz cian y magenta cambia el color aparente del personaje. Usa la lámina de diseño para estimar la paleta y el render 3D para estudiar la diferencia entre tela mate, traje pulido y pelo. Conserva una vista con luz neutra.
- **Pose.** Las tres vistas de la lámina tienen poses y apoyos propios. El SVG normaliza coronilla y suelo de cada figura. Las líneas horizontales se miden en el frente y sirven para revisar alturas, con tolerancia en perfil y espalda.

## Generar la hoja y los planos

[sasha.json](sasha.json) guarda recortes, ejes, niveles del frente, paleta estimada y hashes. Las coordenadas de la lámina se midieron a mano en píxeles desde arriba a la izquierda. La altura de 1,67 m es una decisión de escala para el estudio. Los niveles del dibujo se convierten a metros con `altura × (suelo_y - punto_y) / (suelo_y - coronilla_y)`.

Desde la raíz de PlusD:

```powershell
$blender = 'C:\Program Files (x86)\Steam\steamapps\common\Blender\blender.exe'
& $blender --background --factory-startup --python-exit-code 1 --python 'Construcción para blender/Python/Personajes/model_sheet.py'
```

El script escribe `Model sheet - Sasha.svg` y `Sasha - Planos de referencia.blend` en `Salidas/Sasha/`. Abre el SVG en un navegador o editor vectorial. En Blender usa las vistas ortográficas frontal, izquierda y posterior. Las imágenes están empaquetadas en el .blend y los hitos quedan en una colección visible independiente.

## Retrato por capas

El [generador del retrato](../../../../Construcción%20para%20blender/Python/Personajes/retrato.py) abre la base estilizada CC0, conserva sus UV y recorta el soporte en los hombros. La [ficha del retrato](retrato.json) guarda las dimensiones del pelo, altura de iris y corte del busto. El model sheet guía la revisión visual.

| Colección de Blender | Qué permite revisar |
| --- | --- |
| Rostro y soporte | La clave de forma ajusta mandíbula y orejas de forma reversible. |
| Ojos e iris | Color, tamaño del iris y lectura de la mirada. |
| Marcas y maquillaje | Curvas proyectadas sobre la superficie del rostro. |
| Pelo | Masa principal, perfil del flequillo y mechones por objeto. |
| Cuello y gargantilla | Geometría y espesor de la prenda, con gargantilla adaptada al cuello. |
| Cámaras e iluminación | Cuatro ángulos ortográficos y una comparación con luz neutra. |

Blender conserva mallas, modificadores, curvas, materiales y luces editables en el mismo archivo. Es la herramienta de autoría del retrato.

```powershell
& $blender --background --factory-startup --python-exit-code 1 --threads 8 --python 'Construcción para blender/Python/Personajes/retrato.py'
```

La salida está en `Salidas/Sasha/Retrato/`. Usa `-- --salida <ruta>` para una revisión nueva si has editado el .blend a mano. La máscara de colores bajo el cuello es una aproximación de vestuario sobre el soporte. El retrato permite evaluar silueta y parecido, con el cuerpo completo, pelo fino, prendas completas y exportación a PlusD aún por hacer.
