# Nieves: nieve profunda con relieve real

```powershell
.\tools\NievesNieveProfunda.cmd
```

Camina entre el punto de aparición y el portal del refugio. **F2** alterna entre las mismas marcas dibujadas en una superficie plana y una superficie que se hunde y levanta nieve. **F3** compara el relieve ovalado con la suela pulida sin mover la cámara. **F1** sigue controlando la apariencia de nieve de contacto; son dos capas independientes.

En cada sector hay una cubierta visual de 6 × 9 m partida en tres teselas. Las dos uniones duplican su fila de borde con posiciones, normales y atributos idénticos del mismo grid mundial. La GPU deforma ambos lados con la misma huella. Solo se mantienen cargadas las teselas del sector activo y no crece la cantidad de triángulos respecto a la cubierta única. Tiene un borde suave y una malla de 1,5625 cm en el corredor central de primer plano (6,25 cm en X hacia las orillas). No se aumenta la resolución del terreno paginado. La GPU toma las huellas de botas y los contactos de restos disponibles, hunde los vértices y levanta nieve en el borde. La suela distingue punta, arco y talón, con una transición redondeada y reborde más alto al frente. El dibujo fino se filtra con la distancia. El tiempo entre pasos y los giros modulan la presión; repetir una marca muy próxima y alineada reutiliza la impresión con un tope, en vez de apilar cavidades. El mismo desplazamiento se usa para dibujar y proyectar sombras. El espesor visual es menor en el sendero pisado. Se conservan hasta 256 huellas de botas por sector en CPU durante la sesión y el buffer de GPU sigue limitado a 16 marcas cercanas. La nevada suaviza el relieve y las pisadas antiguas se desvanecen.

El hundimiento visual no supera 10,8 cm antes de atenuación, incluido el control clásico. El reborde no supera 3,2 cm. La altura no afecta la colisión. En el sendero pisado es menor. No es altura de colisión, no cubre todo el mapa y no guarda huellas entre partidas. El modo se activa explícitamente para medir el costo antes de ampliar su alcance.

## Validación y comparación

```powershell
pwsh -NoProfile -File tools/validation/nieves-nieve-profunda.ps1
pwsh -NoProfile -File tools/validation/nieves-suela.ps1
pwsh -NoProfile -File tools/validation/nieves-costura-nieve.ps1
```

La prueba de suela compara geometría clásica y pulida desde arriba y a ras del suelo, manteniendo idénticos los nueve pasos, la luz y el encuadre. Ver el estado del [plan de 36 puntos](NIEVES-ACABADO-36.md).

Vulkan nativo captura la misma cámara baja y las mismas nueve huellas, con y sin geometría desplazada. La prueba conserva el paisaje de control y comprueba cambios localizados en las huellas. La prueba de costura estampa una bota centrada exactamente en la unión, presenta el refugio, va a la torre y regresa por la misma activación de sectores que usa el portal. Comprueba la secuencia 0 → 1 → 0, que la marca no aparezca en la torre, que el paquete de huellas sea idéntico al volver y que coincidan los píxeles alrededor de la huella. El reloj de edad se congela solo para esa comparación.

Inspiración: [Reinventing the Wheel for Snow Rendering, Paolo Surricchio / Santa Monica Studio (GDC 2023)](https://www.gdcvault.com/play/1028917). La dirección es nieve que cambia de forma y responde al mundo, no copiar el solver ni afirmar equivalencia con Ragnarök. El siguiente paso es asignar detalle según distancia conservando bordes compatibles, medir el costo sin validación y extender la cubierta a más zonas solo dentro del presupuesto de GPU.
