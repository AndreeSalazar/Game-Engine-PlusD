# Dirección de arte de Nieves: guion de color

| Momento | Foco | Segundo plano | Fondo |
| --- | --- | --- | --- |
| Atardecer | Madera cálida y entrada | Sendero plateado | Cielo rosa apagado |
| Noche | Porche y rebote cálido bajo el alero | Balizas turquesa más discretas | Montaña azul con silueta legible |
| Ventisca | Umbral cálido y luz próxima | Balizas parcialmente veladas | Fondo frío, menos saturado |

El ajuste se activa con la noche/ciclo solar; `--night-plain-art` conserva la
versión anterior como control. El rebote del porche es una aproximación
difusa en espacio del mundo, localizada en la madera exterior y atenuada por
las juntas. No es un rebote global ni usa ray tracing.

La nieve mezcla tres coberturas a partir de la compactación ya existente,
la pendiente, el espesor de los montículos y una zona irregular de humedad
cerca del escalón. Cambian el color, la respuesta del microrelieve y la
dispersión del brillo. La máscara no cambia la colisión ni simula calor o
agua. Su efecto baja con la distancia y no pinta de húmedo un montículo de
polvo.

`pwsh -File tools/validation/nieves-lighting/nieves-color-script.ps1` captura los tres
momentos a cámara fija y sin bloom. La hoja de contacto coloca las tomas
en color sobre las mismas imágenes en gris para revisar la jerarquía.
Las tomas de detalle y diagnóstico comparten cámara, exposición y luz;
en el diagnóstico azul significa polvo, verde costra y naranja humedad.
No se añaden texturas, mapas de sombras ni pases.

## Sala de radio: referente del encuadre cian

Con el ciclo nocturno activo, al restablecer el relé el plafón rectangular
sobre la mesa de radio proyecta
luz hacia abajo, con una franja de bruma localizada y un pequeño indicador
rojo. La madera conserva brillo irregular en la zona de paso; no se añade
un reflejo de espejo. El tablero bloquea parte de la luz sobre el suelo.
La bruma se corta con la profundidad de la escena: no aparece por delante
de los muebles que deberían taparla. Es un tratamiento de esa zona; el
porche del exterior sigue siendo ámbar.

`--art-studio-shot` reproduce el encuadre tras activar el relé. La prueba
genera una toma del interior con dirección de arte y otra con
`--night-plain-art` bajo las mismas condiciones para comparar.

Referencias de producción: [sombras dirigidas en Luca](https://renderman.pixar.com/stories/stylization-at-pixar)
y [variación de material en Piper](https://renderman.pixar.com/stories/piper).
