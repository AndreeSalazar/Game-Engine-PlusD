# Nieves: depósitos a sotavento

```powershell
.\tools\launchers\nieves\NievesRefugioFab.cmd --forecast 17
.\tools\launchers\nieves\NievesRefugioFab.cmd --forecast 17 --snow-mold-islands
```

La segunda ejecución compara con los montículos aislados del paso anterior.
`--snow-mold-off` sigue desactivando los depósitos moldeados por completo.

## Qué se trasladó de las referencias

- [Midgard, God of War Ragnarök](https://blog.latam.playstation.com/?p=73725):
  contraste entre nieve profunda y superficies de paso. Esta etapa mantiene
  despejada la escalera, no modifica el sistema de huellas.
- [Ambarino, Red Dead Redemption 2](https://www.rockstargames.com/mx/newswire/article/ak19112o9o53k9/the-five-states-red-dead-redemption-2-nature-documentary-by-8-bit-bast):
  variación visible de cobertura en una misma vista. En PlusD se traduce en
  nieve que aflora en los bordes y un depósito largo ligado al obstáculo.
- [Survival, The Division](https://www.ubisoft.com/en-au/game/the-division/news-updates/6bPtlpsk2d0EERn9IDC6XW/the-division-survival-free-dlc-week):
  el refugio se distingue porque la tormenta importa. El futuro ajuste de
  viento y sonido al cruzar la puerta no forma parte de este cambio.

## Cómo funciona

Se lanza un rayo contra el perímetro del refugio en sentido contrario al
viento dominante (el mismo eje que usa la nieve suspendida). La distancia
al borde regula dónde cae la acumulación. Una banda continua comparte la
altura entre la esquina, el lateral y la lengua a sotavento. La altura
del GLB local modula el relieve, no impone su huella. Conserva algunas
acumulaciones chicas y rebaja la nieve cerca de la senda y de los peldaños.

El material, la variación de espesor por clima y los pases Vulkan son los
del molde anterior. No se añaden texturas ni colisiones y no se altera el
GLB descargado. La dirección dominante no gira con las ráfagas: las
ráfagas mantienen su variación independiente.

```powershell
.\tools\validation\nieves-snow\nieves-snow-mold.ps1
```

Compara misma cámara y clima sin molde, con montículos aislados y con el
perfil continuo. También verifica que otra semilla varíe el relieve y que
repetirla reproduzca el resultado.
