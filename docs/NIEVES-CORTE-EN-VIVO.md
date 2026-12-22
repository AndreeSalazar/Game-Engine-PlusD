# Nieves: cortar el GLB durante el impacto

En el muro procedural, **R** primero calcula qué uniones ceden. Si la
pieza apuntada se suelta (o ya estaba suelta), tiene tamaño suficiente y
el golpe supera el umbral del material, se corta **su malla real**. El
plano sale de la posición del golpe en la pieza. PlusD no consulta una
lista de mitades: recorta los polígonos y cierra ambas caras interiores
en ese momento.

Se validan las dos mallas cerradas, sus volúmenes y sus cajas antes de
reemplazar el sólido. La primera mitad conserva el ID y la segunda
recibe otro. Las dos conservan material y pose del fragmento, pesan
según su volumen y se mueven y chocan por separado. El cambio se sube
a Vulkan en el siguiente dibujo, no en cada cuadro. Sin un corte válido
sigue funcionando la fractura por uniones.

```powershell
.\tools\launchers\nieves\NievesVulkanFractura.cmd --fracture-wall --fracture-seed 21
```

Apunta a media altura por el lado izquierdo del muro del refugio y
pulsa **R**. **B** lo restaura. Salir del sector y regresar conserva
las piezas cortadas. El taller y `--fracture-wall-baked` no cambian.

Para comparar el mismo golpe con y sin el corte real:

```powershell
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -First 12 -Last 12 -Seed 21 -Hit left -NoParticles
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -First 12 -Last 12 -Seed 21 -Hit left -NoParticles -NoLiveCut
```

El registro `timeline.jsonl` incluye `mesh_cut`: el fragmento cortado,
el nuevo ID, el eje y el plano local, y los volúmenes antes y después.
`tools/validation/nieves-physics/nieves-live-cut.ps1` comprueba que ese ID corresponda
a otro cuerpo, que las piezas se separen y que el hueco siga siendo
atravesable en el mundo de prueba.

## Límites

Solo piezas convexas y cerradas; un corte válido por golpe, hasta ocho
por muro y sin exceder 64 cuerpos en el sector. Los cortes físicos van
en X o Y para que las dos cajas no empiecen solapadas. El desconchado
diagonal sigue siendo detalle visual y todavía no hay rotación de
cuerpos. No es un cortador genérico de mallas cóncavas o abiertas.
