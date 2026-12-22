# Señal del Paso del Viento

1. En el refugio, mira la carta y pulsa **F** para ver el cruce. Puedes
   probar el receptor junto a ella con **F**: al inicio solo hay estática.
2. Pulsa **E** para cruzar. Ve a la torre y pulsa **F** apuntando al panel
   ámbar en la base del mástil. Oyes el arranque; al terminar, se encienden
   el panel y las balizas turquesa en los dos sectores.
3. Vuelve al marco, cruza con **E** y sigue las balizas al refugio.
   Al acercarte a la mesa dentro del refugio, la radio confirma la señal
   una vez. **F** permite volver a oírla.

Ejecuta `tools\launchers\nieves\NievesRefugioFab.cmd --forecast 17 --weather-at 86` desde la
raíz para fijar las condiciones de ventisca de la prueba. Sin
`--weather-at`, el clima sigue avanzando.

## Contrato de motor

- `plusd-game::SignalLink`: estado independiente del render, audio y mapa,
  con transición apagado → arrancando → conectado. `aimed_use` localiza un
  blanco dentro del rayo y del alcance. El estado vive en la sesión y no se
  reinicia al cargar otro sector; no se persiste entre partidas.
- Configuración opcional `service_link` en la escena de Nieves:
  `console` y `receiver` son offsets XYZ respecto al relé y refugio;
  `guides` contiene hasta cuatro XZ por sector, relativos al marco de cruce.
  Otros mapas no adquieren objetos ni sonidos por defecto.
- El núcleo es reutilizable. Este nivel es el primer adaptador; sus
  balizas, emplazamientos y sonidos no son constantes del núcleo.
- En Vulkan las piezas son mallas pequeñas en los lotes estáticos. No hay
  texturas nuevas ni pasadas adicionales. Se actualizan 80 bytes en el
  uniforme existente solo al cambiar de sector, estado o modo. Cada sector
  tiene hasta cuatro derrames de luz cerca de las balizas. La nieve
  compactada responde de forma distinta a la suelta sin pintar una línea:
  la nevada reciente y los ventisqueros suavizan el contraste.

## Prueba

`pwsh -File tools/validation/nieves-world/nieves-service.ps1` comprueba los cruces reales
en Vulkan, el disparo de interacción por puntería, la señal al volver, un
par de capturas sobre el mismo encuadre, una toma sin bloom y un WAV con
estática, arranque y señal. El test Rust `walkable_nieves_route` recorre
las balizas con suelo y colisiones, abre la puerta y alcanza el receptor.
El p95 se toma en encuadres fijos y excluye el cambio de sector. No
sustituye una pasada instrumentada a pie ni un playtest sin mapa.
