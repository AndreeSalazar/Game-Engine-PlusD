# Noche dinámica en Nieves

`tools\launchers\nieves\NievesNoche.cmd` empieza al atardecer y avanza sin acoplar la hora
al clima. El ciclo de ejemplo dura seis minutos reales. Para una noche
fija y la ventisca de referencia:

```powershell
.\tools\launchers\nieves\NievesRefugioFab.cmd --solar-hour 22.2 --forecast 17 --weather-at 86
```

Sin `--weather-at`, la nevada y el viento continúan variando.
`--night-cycle --solar-hour 17.55 --day-length 360` arranca el ciclo
interactivo. Los lanzadores previos no cambian si no se activa el ciclo
o se pide una hora solar.

- El sol cede la luz direccional a la luna con ambas intensidades cerca
  de cero en el relevo. Se conserva la luz ambiental y se reutilizan las
  sombras existentes: no hay un segundo mapa de sombras para la luna.
- La bruma baja usa profundidad y un intervalo analítico junto al suelo.
  Su densidad se desplaza con el viento en coordenadas del mundo y
  deja leer primero el marco de la puerta y la baliza cercana.
- La exposición se interpola por ubicación y luz interior con límites.
  Es una adaptación dirigida por escena, no un histograma automático.
  El farol ilumina el suelo exterior según la abertura de la hoja.
- Los copos y la nieve baja se oscurecen con el ambiente. No hay
  texturas nuevas ni pases adicionales: 32 bytes en el uniforme existente.

`pwsh -File tools/validation/nieves-lighting/nieves-night.ps1` compara atardecer, noche
despejada, ventisca nocturna y puerta cerrada. Mismo encuadre, ambas
transiciones de sector y bloom desactivado. Una toma adicional sin capa
baja valida por separado que la bruma atenúa la baliza distante. El p95
es de ese encuadre,
no de una caminata completa.

El [guion de color](NIEVES-GUION-COLOR.md) documenta las tres tomas y el acabado localizado de las superficies.

Las balizas iluminan hacia abajo y dejan manchas turquesa sobre el camino.
El farol del porche conserva sus oclusores y refuerza el ámbar de los
escalones, mientras que el haz interior sigue la abertura de la hoja.
La intensidad se añade solo al anochecer; no se sube la exposición general.
`pwsh -File tools/validation/nieves-lighting/nieves-light-pools.ps1` compara la misma toma
sin bloom ni cambio de clima, comprueba la nieve iluminada y vigila que
el fondo conserve su nivel.
