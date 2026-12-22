# Nieves: el muro cambia de patrón

`--fracture-wall` le da al refugio y a la torre dos fracturas distintas
del mismo GLB. Al abrir Nieves se construyen ambos patrones en CPU, antes
de jugar. Cada patrón divide el sólido cerrado en celdas de tamaños
distintos, comprueba que las piezas cierren y conserven el volumen, y
calcula masa, apoyos y uniones. El juego mantiene los daños al salir
y volver. **B** reconstruye el patrón del lugar, no sortea otro.

**R** toma el punto que mira la cámara. La tensión se atenúa con la
distancia y varía según la unión y la forma del patrón. Un golpe al
borde deja intacto el otro lado con más facilidad que uno al centro.
No es una lista de animaciones predeterminadas: cambian los IDs de las
piezas que se sueltan, los apoyos que quedan y las rutas entre escombros.

```powershell
.\tools\launchers\nieves\NievesVulkanFractura.cmd --fracture-wall
.\tools\launchers\nieves\NievesVulkanFractura.cmd --fracture-wall --fracture-seed 21
.\tools\launchers\nieves\NievesVulkanFractura.cmd --fracture-wall --fracture-seed random
```

Sin argumento, la semilla depende del mundo y de `Muro.recipe.json`.
Una semilla numérica repite el resultado. `random` elige una al iniciar y
la imprime para poder repetirla. **E** cruza al otro lugar. El modo
`--fracture-wall-baked` conserva el muro fijo como referencia.

## Comparar el mismo cuadro

```powershell
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -First 24 -Last 24 -Seed 21 -Hit left
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -First 24 -Last 24 -Seed 21 -Hit right
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -First 24 -Last 24 -Seed 44 -Hit left
```

`-Hit` acepta `left`, `center`, `right` y `high`; `-Power` ajusta
la intensidad del impacto de laboratorio. La telemetría guarda la
huella del patrón, la semilla efectiva y el punto y fuerza del golpe.
En modo juego también puedes ajustar la fuerza inicial con
`--fracture-power 2.0` y apuntar libremente.

La ruta procedural corta un GLB cerrado y convexo, no un edificio
arbitrario. Los planos que dividen las celdas siguen alineados a los
ejes para que sus cajas físicas no se invadan. Los cortes diagonales
de los fragmentos son detalle visual. Si el golpe suelta una pieza
grande, [el corte en vivo](NIEVES-CORTE-EN-VIVO.md) puede dividirla en
dos cuerpos. Aún no se simula rotación.
