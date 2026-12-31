# M37 · Transición entre accesorio y modelo articulado

En un encuentro con los gestos PAC2, la postura de reposo y la marcha pueden conservar un objeto en las manos. La malla del actor incluye su versión compacta, con los vértices del accesorio ligados a la mano y la marca de ocultación 0x80000000 de M31. El perfil opcional `outbreak.resonance.presentation.grip_track` nombra una pista JSON relativa al directorio de la escena. El proyecto debe exportar juntos malla, banco y pista. Sin pista, se mantiene la representación anterior.

## Contrato de autoría

El archivo admite hasta 65 536 bytes. Contiene `version` igual a 1, `scale` entre 0,25 y 2 y `clips` con cuatro listas ordenadas como PAC2. Cada lista tiene 50 muestras, incluidos los dos extremos. La muestra 0 expresa la posición compacta y las muestras 1 a 49 corresponden a los pasos de acción a 15 Hz. Una muestra contiene doce números finitos entre −4 y 4.

| Índices | Magnitud |
| --- | --- |
| 0–2 | Centro en metros, derecha, arriba y adelante respecto al actor |
| 3–4 | Giro horizontal relativo y elevación en radianes |
| 5 | Peso del vuelo de 0 a 1, cero en ambos extremos |
| 6–8 y 9–11 | Contactos de las palmas derecha e izquierda, en los mismos ejes |

Fuera del gesto se dibuja el accesorio mediante la piel del actor. Durante el gesto el shader oculta esos vértices y el encuentro coloca su objeto articulado según la pista. El giro usa el arco corto. Los dos enlaces efímeros se atenúan al terminar la transferencia. Los puntos de llegada corresponden al modelo de referencia de siete piezas. Adaptar otro modelo exigiría exponer esos dos puntos locales en el perfil. Las manos son muestras de autoría. La pista no resuelve las colisiones de dedos en vivo.

La reacción al golpe usa la duración correspondiente a cada impulso. Al morir, el cuerpo conserva la reacción que llevaba en el instante del contacto. Se mantienen el daño, la duración de la interrupción de los supervivientes y las decisiones de IA.

## Verificación

Desde la raíz del motor, ejecutar `tools/plusd.ps1 -Offline -Run -Release -Backend ash -Project <proyecto>`. Usar las variables del ensayo de [M36](M36-GESTOS.md) para reproducir el gesto en el patio. Las pruebas cubren límites de pista, giro del actor, visibilidad en reposo y recuperación, así como el estado de reacción al producirse la baja.

Windows, RTX 3060, validación Vulkan, 194 pruebas de aplicación y 83 del backend superadas, una ignorada. Ensayos de cuatro disposiciones de enemigos y secuencia de 580 cuadros a 720p. La instalación oficial completó 600 cuadros en 5,330 s a 1920 × 1080 con superficie alta, reflejos planares y rasterización, 112,58 FPS de media. Es una comprobación corta en una sola escena. El modelo con accesorio tiene 34 718 vértices y 44 874 triángulos. Quedan por medir el coste aislado del accesorio y el rendimiento con trazado de rayos.
