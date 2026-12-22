# Nieves: sombras entre el banco y la pared

En el refugio, el nuevo retorno de madera une el banco de radio con la pared
derecha. Apunta a la caja verde con **F** para deslizarla hacia la pared
26,5 cm; apunta a ella de nuevo para devolverla. **F** en el farol cambia
solo el farol. El plafón cian sigue dependiendo del relé.

La misma caja de volumen aproximado y el mismo desplazamiento gobiernan la
visibilidad desde cada fuente, sin coordenadas de pantalla. La penumbra se
calcula con las dimensiones del emisor y la separación del bloqueador y
receptor. Ese cálculo se aplica a la madera horizontal y al lado interior de
la pared, sin un decal separado que termine en la arista. La iluminación del
farol y la del plafón se atenúan por separado. Fuera del rincón no se evalúa
el nuevo bloqueador. No hay ray tracing de la escena, mapas de sombras
adicionales ni texturas nuevas.

El esmalte de la taza tiene un reflejo más estrecho que el de la madera, que
mantiene su rugosidad salvo donde hay humedad. El vidrio del farol tiene un
núcleo cálido, bordes más oscuros y variación de transmisión. La caja conserva
una pintura semimate.

Desde la raíz: `.\tools\launchers\nieves\NievesNoche.cmd --solar-hour 22.2 --forecast 17`.
Para comprobar sin bloom añade `--service-no-bloom`. La comparación controlada
está en `.\tools\validation\nieves-lighting\nieves-corner-shadow.ps1`: dos posiciones y dos
vistas, con las luces separadas y con el bloqueador visible pero sin su
sombra en cada control. Cada par conserva la misma exposición; la exposición
puede variar entre estados del farol, tal como ocurre en la escena.
Salida: `target/nieves-corner/`.
