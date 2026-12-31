# M38 · Acciones, retorno e impresión de tinta

El consumidor es el encuentro opcional de la costa en Vulkan nativo. El contenido, las curvas de pose y los sonidos pertenecen al proyecto externo. La aplicación conecta las bajas confirmadas con la animación y la cámara. El renderer recibe la fase de pose, el medidor y una fase de tinta opcional.

## Contratos

- En resonance, companion_file selecciona un perfil de versión 1 junto a grip_track y un banco PAC3. Los bancos anteriores mantienen sus rangos. El lector de upload.rs valida la cola, los pesos y la división exacta de ocho acciones. Cada acción se interpola dentro de su rango en terrain.vert. El banco del ensayo añade 200 poses de 115 articulaciones, 1 104 000 bytes de matrices.
- outbreak.rs registra los contactos nuevos una vez por paso de simulación. companion.rs conserva hasta ocho posiciones por salida. El bocado otorga munición únicamente al completarse. La llamada anticipada cancela las pendientes. El arma queda indisponible mientras viaja y al comer. No hay un segundo impacto de combate durante la aparición gigante.
- companion/display.rs usa el largo axial de la geometría en la apertura de presentación para ajustar la escala. La distancia se mide desde el punto de salida del jugador. Una vez superado el umbral, se sortea una espera. La llamada manual tiene prioridad hasta el inicio del regreso. En captura se fija la semilla para poder reproducir la prueba.
- session.rs interpola la fase de tinta entre los pasos 15 y 25 del retorno gigante. El perfil la habilita mediante ink_impact, falso por omisión. El mapa de refugio tiene prioridad. El canal z del segundo vector de refugeRoute reserva de −2 a −1 para la fase codificada como −1 menos la fase. Cero lo desactiva. El indicador conserva su canal w.
- compose.frag aplica ink-impact.glsl al color de pantalla antes del medidor, solo en vista final. El cálculo se hace por píxel durante el efecto, sin textura adicional, lectura de historial ni pase nuevo. No se midió el coste aislado.

## Prueba local

En PowerShell desde el motor, con el proyecto que contiene los recursos privados, ejecutar en una sesión de prueba.

```powershell
$env:PLUSD_PULSE_PRACTICE='1'
$env:PLUSD_VK_ENCUENTRO='companion-study'
$env:PLUSD_VK_ENTRADA_FIJA='1'
$env:PLUSD_VK_VALIDATION='1'
$env:PLUSD_VK_FRAMES='858'
& ./tools/plusd.ps1 -Offline -Run -Release -Backend ash -Project $proyecto
```

Se esperan dos disparos, recarga, descarga, tres mordidas, eructo, regreso gigante y agarre. Con companion-call y 542 cuadros se espera la llamada antes de la primera mordida. El modo de captura silencia la reproducción de audio. La práctica omite el progreso guardado. Sin el proyecto externo se pueden ejecutar las pruebas de estados y validación con tools/plusd.ps1 -Offline -Backend ash.

En Windows con RTX 3060, validación Vulkan y raster, se verificaron las dos rutas en el Patio de prueba y el recorrido completo con el lanzador oficial. En la prueba oficial de 1920 × 1080 sin captura continua, 858 cuadros en 8,068 s dieron una media de 106,34 FPS. La simulación usa paso fijo. La cifra corresponde al recorrido corto y no mide mínimos ni trazado de rayos.
