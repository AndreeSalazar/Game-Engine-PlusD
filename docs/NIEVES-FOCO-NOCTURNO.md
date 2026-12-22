# Nieves: dirección de luz en el refugio

Con el relé activo, el plafón concentra la luz sobre la mesa de radio. La
fuente conserva sus coordenadas y su tamaño para las sombras de la caja y la
taza. El alcance lateral se reduce, queda un haz estrecho en la bruma local y
el farol conserva su color cálido. Con la puerta abierta, un leve rebote
ámbar marca el umbral en el suelo; desaparece conforme la hoja se cierra.
La adaptación visual usa el plafón como referencia si se apaga el farol.
El visor de la radio conserva barras legibles en gris, mientras el
papel del mapa tiene un acabado mate y no destaca por encima del visor.

No se usan ray tracing, luces de GI nuevas, mapas de sombras extra ni nuevos
pases de pantalla. El brillo selectivo existente no se aumenta. Este trabajo
toma el contraste de la clínica de [Never Fade Away](https://oggyart.artstation.com/projects/48qLnl)
y la puesta en escena dinámica descrita en [Bringing Light to Night City](https://gdcvault.com/play/1027959/Advanced-Graphics-Summit-Cyberpunk-2077).
No reutiliza sus modelos, imágenes ni shaders.

Desde la raíz: `.\tools\launchers\nieves\NievesNoche.cmd --solar-hour 22.2 --forecast 17`. Restaura
el relé, vuelve al refugio y camina desde el umbral hasta la radio.
`--service-no-bloom` desactiva el halo; `--focus-flat` conserva la luz anterior
para comparar. La prueba `.\tools\validation\nieves-lighting\nieves-focus.ps1` lleva la cámara por
las colisiones del cuarto y captura la ida y el regreso, en ventisca, con
la misma exposición y sin bloom. Los resultados quedan en
`target/nieves-focus/`.
