# Nieves: de la senda dura al polvo

Inspiración visual: la nieve que cede en [Midgard, God of War Ragnarök](https://blog.latam.playstation.com/?p=73725).
La geometría, las huellas y el audio son propios de PlusD, no assets del juego.

```powershell
.\tools\launchers\nieves\NievesRefugioFab.cmd --forecast 17
```

Camina junto a los escalones y luego bordea el lateral derecho del refugio,
sobre la nieve acumulada. `--snow-step-classic` conserva el contacto anterior
para hacer una comparación. No se cambian las colisiones del suelo ni de la
cabaña y no se agregan descargas.

## Qué se sincroniza

- La banda de nieve guarda una cuadrícula local de espesor. Rust consulta la
  misma cuadrícula y diagonal que usa la malla Vulkan y aplica la misma dosis de
  nieve del shader. Fuera de esta banda se sigue usando el suelo y la cobertura
  ya existentes. La malla fina solo se prepara para el refugio, descarta vértices
  sin cara visible y no se vuelve a subir cada cuadro.
- El paso conserva dureza y presión. En nieve profunda se deforma la superficie
  y su sombra; la bota empuja un borde más claro, suelta más partículas y la
  cámara acompaña el hundimiento con una amortiguación breve. En la senda dura
  la marca sigue siendo principalmente superficial. El relieve respeta el
  espesor disponible para no abrir un agujero bajo las capas finas.
- Se mezclan los mismos bancos de sonido de PlusD: polvo, nieve compactada y
  costra. La dureza controla la mezcla; presión y hundimiento controlan el
  volumen. El pie no elige un sonido al azar o por una zona distinta de la huella.
- La nieve posterior todavía rellena las marcas según su depósito y exposición.
  No se persigue una simulación granular ni se modifica la movilidad del jugador.

## Comparación verificable

```powershell
.\tools\validation\nieves-snow\nieves-snow-steps.ps1
```

Captura la pisada clásica y la nueva con cámara y clima fijos, y exporta un
WAV de los mismos seis apoyos: primero tres en la senda, pausa, luego tres
en el polvo. El exportador usa los mismos pesos, clips y ganancia que el mezclador
en vivo. El reporte separa el hundimiento estimado, el reparto del audio, el
número de partículas candidatas y el presupuesto de la malla. Verifica también
Vulkan y sincronización.
