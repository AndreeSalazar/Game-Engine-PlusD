# Nieves: profundidad en la mesa de radio

En el refugio nocturno, la lámpara cian se enciende al recuperar la señal del relé.
La escena conserva el ámbar del farol y la penumbra fuera del área de trabajo. No
hay ray tracing, texturas nuevas ni pases Vulkan adicionales.

- **Rebote difuso local:** dos lóbulos analíticos en la mesa y su respaldo, con
  caída en metros y respuesta según la normal y el color de cada material. El
  rebote de la madera es más cálido que la fuente. No es GI para todo el refugio.
- **Contacto:** máscara en coordenadas del cuarto bajo la radio, la taza, el
  farol y las patas. Solo afecta la iluminación indirecta de la madera junto a
  esos apoyos; no aumenta el radio del AO de pantalla ni depende de la cámara.
- **Silueta:** dos cables estáticos de malla y sus conectores. La cubierta oscura
  recibe un filo cian al mirar la fuente en contraluz. Sin colisión de jugador,
  fuera de su altura de alcance.
- **Bloom:** solo los tubos cian y el LED rojo ganan un halo de la primera corona
  del filtro HDR existente. El LED usa el canal rojo para no depender de la
  luminancia verde, sin bajar el umbral para el resto de la imagen.

## Probar

Desde la raíz: `.\tools\launchers\nieves\NievesNoche.cmd --solar-hour 22.2 --forecast 17`. Activa
el relé con F, vuelve por el portal y entra al refugio. Añade
`--service-no-bloom` para comprobar que el volumen no depende del halo.

`.\tools\validation\nieves-lighting\nieves-radio-depth.ps1` compara tres capturas del mismo
encuadre: versión anterior, rebote y contacto sin bloom, y todo con bloom. Usa
la misma hora, semilla, clima y exposición; verifica cambios en regiones de la
mesa, el pie de la mesa y los emisores, y que no cambie la pared distante. También
ejecuta dos comparaciones A/B invirtiendo el orden durante un paseo corto que
usa las colisiones del cuarto. El p95 es tiempo entre cuadros, no tiempo aislado
de la GPU ni garantía de 60 fps. Las imágenes y registros quedan en
`target/nieves-radio-depth/`.
