# Nieves: taza móvil y sombra del plafón

Desde la raíz del proyecto, abre `.\tools\launchers\nieves\NievesNoche.cmd --solar-hour 22.2 --forecast 17`.
Restaura el relé, vuelve al refugio y apunta a la taza de la mesa. **F** la
desliza 46 cm; otro **F** apuntando a su posición nueva la devuelve. El
deslizamiento se limita al tablón. La taza reutiliza el esmalte del modelo,
con un borde redondeado y un interior hueco. No necesita una textura adicional.

La iluminación usa el mismo desplazamiento que la malla. Para el plafón,
proyecta secciones circulares aproximadas de la taza sobre la mesa y calcula
una penumbra que se ensancha según la distancia de la sección a la madera y
el tamaño del emisor. El farol conserva su propio bloqueo y la sombra de
contacto se mueve con la base. No depende de la cámara, no usa ray tracing
de la escena y no añade un pase Vulkan. Este cálculo está acotado a la
taza y a la mesa, no sustituye las sombras del resto de la cabaña.

`.\tools\validation\nieves-lighting\nieves-cup-shadow.ps1` prueba las dos posiciones y una
segunda cámara. Cada foto tiene un control que cambia solo la sombra directa
del plafón: conserva la geometría, la sombra de contacto, el farol y la
exposición. Todas se toman sin bloom. Imágenes y registros quedan en
`target/nieves-cup/`.
