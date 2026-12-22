# Nieves: derrumbe y nieve reactiva

```powershell
.\tools\launchers\nieves\NievesDerrumbe.cmd --fracture-seed 7
```

Acércate al muro a la derecha del refugio. **R** golpea donde apuntas,
**P** empuja escombros sueltos, **B** recompone el muro y **F8** enciende
la linterna. Con **E** pasas del muro de ladrillo al de piedra.
`--fracture-material wood` prueba madera; también acepta `brick` y `stone`.
Sin semilla explícita, este lanzador abre el [modo de ruinas variado](NIEVES-RUINAS.md), con semilla nueva y cuerpos que pasan a reposo. La semilla numérica mantiene la referencia del laboratorio salvo que actives `--collapse-varied`.

- **Cuerpos:** giran alrededor de Z, el eje que sale de la cara del
  muro. Los contactos pueden frenarlos, cambiarles el giro y pasar
  impulso a otros trozos. Hay tope de giro y paso fijo de 120 Hz.
  Las colisiones usan cajas envolventes rotadas, no colisión convexa
  de seis grados de libertad. El corte en vivo sigue disponible al
  salir el fragmento; no corta otra vez un bloque ya inclinado.
- **Materiales:** ladrillo con mortero que puede ceder antes del
  desconchado; piedra más resistente, facetada y con menos rebote;
  madera más ligera, con fibras y geometría alargadas según la veta.
  Los perfiles siguen en `FractureMaterials.json`.
- **Nieve:** al aterrizar se levanta una ráfaga de nieve. Cada sector
  guarda hasta ocho surcos/sombras de contacto y cubre parte del borde
  bajo de los escombros. Los surcos se conservan al alejarte y volver
  en la misma partida. Son cambios del sombreado, no depresiones en la
  geometría o en el suelo físico. **B** limpia las marcas de ese muro.
- **Acabado:** el detalle de vetas y poros se filtra según la distancia
  y el tamaño en pantalla, y las partículas pequeñas se desvanecen
  gradualmente. La linterna se puede usar de cerca. Este nivel de
  detalle es de sombreado y partículas; no cambia de malla a distancia.

## Comparar y medir

```powershell
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -Collapse -Material wood -Seed 21 -Hit center -First 24 -Last 24
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -Collapse -Seed 7 -Hit left -First 72 -Last 72 -NoSnow
pwsh -NoProfile -File tools/validation/nieves-physics/nieves-collapse.ps1
```

`-NoSnow` apaga surcos y contacto sin cambiar la física. `timeline.jsonl`
registra ángulo, contactos angulares, transferencias de impulso y marcas.
La prueba intenta cruzar entre escombros o dar un rodeo real si bloquean
la salida; no quita colisiones. Mide el intervalo completo entre cuadros
(p95 y peor caso), el cuadro del impacto y su ventana de seis cuadros.
El dato de envío CPU mide el tiempo de pared del callback, incluida la
espera de presentación; no son timestamps internos de GPU.

Medición de referencia: RTX 3060, 1600×900, Vulkan nativo, muro de
ladrillo con semilla 7 y dos recorridos sin capa de validación. p95 de
13,29 y 13,52 ms; cuadro del impacto de 14,04 y 15,00 ms. El peor
cuadro medido fue 15,00 ms. El derrumbe produjo 31 transferencias
de impulso, 8 marcas de nieve y un giro máximo cercano a 100°.
Es el presupuesto de un muro en esta prueba, no el de un mapa lleno
de derrumbes.
