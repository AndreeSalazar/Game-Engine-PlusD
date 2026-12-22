# Nieves: nieve profunda con relieve real

```powershell
.\tools\launchers\nieves\NievesNieveProfunda.cmd
```

Camina entre el punto de aparición y el portal del refugio. **F2** alterna entre las mismas marcas dibujadas en una superficie plana y una superficie que se hunde y levanta nieve. **F3** compara el relieve ovalado con la suela pulida sin mover la cámara. **F1** sigue controlando la apariencia de nieve de contacto; son dos capas independientes.

En cada sector hay una cubierta visual de 6 × 9 m partida en tres teselas. Las dos uniones duplican su fila de borde con posiciones, normales y atributos idénticos del mismo grid mundial. La GPU deforma ambos lados con la misma huella. Solo se mantienen cargadas las teselas del sector activo y no crece la cantidad de triángulos respecto a la cubierta única. Tiene un borde suave y una malla de 1,5625 cm en el corredor central de primer plano (6,25 cm en X hacia las orillas). No se aumenta la resolución del terreno paginado. La GPU toma las huellas de botas y los contactos de restos disponibles, hunde los vértices y levanta nieve en el borde. La suela distingue punta, arco y talón, con una transición redondeada y reborde más alto al frente. El dibujo fino se filtra con la distancia. El tiempo entre pasos y los giros modulan la presión; repetir una marca muy próxima y alineada reutiliza la impresión con un tope, en vez de apilar cavidades. El mismo desplazamiento se usa para dibujar y proyectar sombras. El espesor visual es menor en el sendero pisado. Se conservan hasta 256 huellas de botas por sector en CPU durante la sesión y el buffer de GPU sigue limitado a 16 marcas cercanas. La nevada suaviza el relieve y las pisadas antiguas se desvanecen.

El hundimiento visual no supera 10,8 cm antes de atenuación, incluido el control clásico. El reborde no supera 3,2 cm. La altura no afecta la colisión. En el sendero pisado es menor. No es altura de colisión, no cubre todo el mapa y no guarda huellas entre partidas. El modo se activa explícitamente para medir el costo antes de ampliar su alcance.

## Nivel de detalle por distancia (LOD)

El modo jugable usa LOD por defecto. La malla fina conserva 184.320 triángulos entre las tres teselas; si las tres quedan lejos, se dibujan 74.160. Cada tesela mide la distancia horizontal al punto más cercano de su rectángulo. Recupera el detalle al entrar a 2,5 m y solo lo reduce al salir de 3,4 m, para no alternar continuamente al caminar junto al umbral. El nivel lejano usa una de cada cuatro filas en Z excepto en los bordes; a cada lado de una unión interior conserva 37,5 cm de triángulos finos. Eso mantiene la forma incluso si se imprime una bota en el borde entre niveles. La posición y la colisión del jugador no cambian.

Escena y sombras seleccionan el mismo rango de índices; los vértices son compartidos entre niveles. No se suben buffers ni se espera a la GPU al cambiar de nivel en un sector activo. La contrapartida es un rango adicional de índices residentes por tesela: no es una optimización de VRAM. `--deep-snow-fixed` mantiene toda la cubierta fina para comparar. Las fotos fijas anteriores mantienen su encuadre y geometría; `--deep-snow-mixed-seam --capture <png>` fuerza dos teselas gruesas junto a una fina.

## Polvo y contactos con la cubierta

Al pisar dentro de la cubierta aparece un soplo corto de hasta 36 partículas de GPU, más débil en nieve compacta. El emisor toma la posición real de la suela, no la cámara, y caduca en menos de medio segundo. Al cruzar el portal se descarta el soplo; el historial de huellas sí queda en su sector.

`./tools/launchers/nieves/NievesNieveProfunda.cmd --collapse-demo --fracture-seed 21` coloca la misma cubierta de 6 × 9 m debajo del muro de pruebas en vez de en el camino. Al caer un fragmento sobre la cubierta, su polvo de nieve nace en la superficie visible; fuera de la cubierta conserva el suelo original. El polvo de fractura que nace a la altura del golpe no cambia. La malla, las sombras y el emisor comparten la fórmula GLSL de espesor, compresión, relieve y envejecimiento. Se evalúa en el centro del contacto; no es colisión por partícula, no hace lectura de GPU a CPU y no cambia el solver ni el suelo que usa el jugador.

## Fresca, compactada y costra

Las pisadas conservan la dureza del lugar donde nacieron. Eso cambia su relieve, la cantidad de polvo y el banco de sonido, sin tocar la colisión. La prueba con audio y los controles están en [Nieves: superficies](NIEVES-SUPERFICIES.md).

La nevada también [rellena el fondo de las huellas según el terreno y el abrigo](NIEVES-RELLENO.md), sin recuperar marcas cuando se derrite la nieve fresca.

## Validación y comparación

```powershell
pwsh -NoProfile -File tools/validation/nieves-snow/nieves-nieve-profunda.ps1
pwsh -NoProfile -File tools/validation/nieves-snow/nieves-suela.ps1
pwsh -NoProfile -File tools/validation/nieves-snow/nieves-costura-nieve.ps1
pwsh -NoProfile -File tools/validation/nieves-snow/nieves-nieve-lod.ps1 -Perf
pwsh -NoProfile -File tools/validation/nieves-snow/nieves-impacto-nieve.ps1 -Tour
```

La prueba de LOD compara dos capturas de la misma huella en una unión fina/gruesa con sincronización Vulkan validada. Con `-Perf` también recorre el refugio y la torre cuatro veces (fijo, adaptativo, adaptativo, fijo), sin capas de validación. Registra triángulos de nieve, p95 de tiempo entre cuadros y promedios de GPU de los pases completos de sombras y escena; no pretende aislar o extrapolar la carga de toda la GPU a un mapa grande.

En la RTX 3060 a 1600 × 900, el recorrido bajó de 184.320 a aproximadamente 91.200 triángulos de nieve por cuadro. GPU, sombras + escena: 13,68–13,86 ms en fijo frente a 12,37–12,43 ms en adaptativo. El p95 entre cuadros pasó de 16,22–16,74 ms a 15,46–15,48 ms, sin una mejora consistente del peor cuadro. En la captura mixta, la diferencia máxima en 13.500 píxeles alrededor de la huella fue de 1/255 por canal. El rango grueso añade 889.920 bytes de índices al sector activo, antes de alineación.

La prueba de suela compara geometría clásica y pulida desde arriba y a ras del suelo, manteniendo idénticos los nueve pasos, la luz y el encuadre. Ver el estado del [plan de 36 puntos](NIEVES-ACABADO-36.md).

Vulkan nativo captura la misma cámara baja y las mismas nueve huellas, con y sin geometría desplazada. La prueba conserva el paisaje de control y comprueba cambios localizados en las huellas. La prueba de costura estampa una bota centrada exactamente en la unión, presenta el refugio, va a la torre y regresa por la misma activación de sectores que usa el portal. Comprueba la secuencia 0 → 1 → 0, que la marca no aparezca en la torre, que el paquete de huellas sea idéntico al volver y que coincidan los píxeles alrededor de la huella. El reloj de edad se congela solo para esa comparación.

Inspiración: [Reinventing the Wheel for Snow Rendering, Paolo Surricchio / Santa Monica Studio (GDC 2023)](https://www.gdcvault.com/play/1028917). La dirección es nieve que cambia de forma y responde al mundo, no copiar el solver ni afirmar equivalencia con Ragnarök. Quedan pendientes la persistencia en disco, ampliar la cubierta solo dentro del presupuesto de GPU y conectar la acumulación con una cobertura de terreno más amplia.
