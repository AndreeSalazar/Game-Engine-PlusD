# Nieves: sólido y giro en 3D

```powershell
.\tools\launchers\nieves\NievesFisica3D.cmd --fracture-seed 21
```

Apunta al lado izquierdo del muro del refugio a media altura y pulsa
**R**. **P** empuja escombros; **B** reconstruye. Usa
`--fracture-material stone` o `--fracture-material wood` para probar
otros materiales. El modo anterior por celdas de plano sigue disponible
en `tools\launchers\nieves\NievesCeldas.cmd`.

## Qué se compara

```powershell
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -Collapse -Cells -Seed 21 -Hit left -First 24 -Last 24 -NoParticles
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -Collapse -Volume -Seed 21 -Hit left -First 24 -Last 24 -NoParticles
pwsh -NoProfile -File tools/validation/nieves-physics/nieves-fisica3d.ps1
```

Las dos primeras pruebas parten del mismo muro y reproducen el mismo
golpe. `-Cells` usa cortes en el plano XY y colisionadores prismáticos.
`-Volume` distribuye los puntos en XYZ: hay caras que atraviesan la
profundidad y fragmentos que no recorren todo el espesor. Al aceptar un
corte, se sustituyen las mallas y los colisionadores en la misma
transacción. Cada fragmento se dibuja con el cuaternión y el pivote de
la simulación; normales y sombras usan la misma pose.

El registro por cuadro distingue poses, estado de reposo, cuerpos
nuevos y profundidad de las caras. El recorrido registra por separado
el tiempo de generar/validar el corte y el de aceptar sus colisionadores,
además del cuadro completo. El filo de la grieta se comprueba con
volúmenes cerrados y caras interiores por pares; no con el color
o el número de partículas.

## Alcance

Los cuerpos giran alrededor de los tres ejes. El tensor de inercia y
el centro de masa se integran sobre cada proxy convexo, con densidad
uniforme y una regularización pequeña del tensor. La fase amplia
usa cajas; la prueba convexa en 3D usa normales de las caras y cruces
de aristas. Se recorta la zona de contacto a hasta cuatro puntos por
pareja y se resuelven siete iteraciones de impulsos, con fricción y
rebote. El paso exterior es de 120 Hz con 1–4 subpasos acotados.
Al asentarse, los cuerpos conservan colisión y pueden despertar.

La CPU calcula la física y la GPU recibe poses y mallas. El suelo se
muestrea por altura contra vértices transformados. No es un solver FEM,
ni corta mallas cóncavas arbitrarias, ni garantiza detección continua
exacta para cualquier velocidad. Tampoco conserva todavía el historial
de impulsos entre cuadros. Las uniones macroscópicas del muro siguen
siendo el grafo de Nieves, no un modelo de tensión de un medio continuo.

El mapa de fórmulas, lecturas, video y pruebas está en
[Referencias de física para PlusD](FISICA-PRO-REFERENCIAS.md).
El [laboratorio estructural](NIEVES-ESTRUCTURA.md) añade un modo independiente de pérdida de apoyo y redistribución de carga.

## Resultados medidos

Con el mismo golpe de prueba, cerraron 5 celdas de ladrillo, 6 de piedra
y 4 de madera. El replay de ladrillo conservó el volumen, normalizó
los cuaterniones y repitió las poses; pasados 10 segundos, 17 trozos
estaban en reposo. En la caminata de semilla 7, el montón obligó a
bordear el muro; el recorrido acabó sin retirar colisiones. En la
RTX 3060 a 1600×900: p95 **13,72 ms**, cuadro del impacto **14,24 ms**
y peor cuadro alrededor de **14,42 ms** en esa pasada. Generar el corte
y aceptar los nuevos cuerpos costó aproximadamente **0,29 ms** en el
callback de ese impacto, **sin** incluir actualización de mesh/render.
Es un muro de prueba, no un presupuesto para una ciudad.
