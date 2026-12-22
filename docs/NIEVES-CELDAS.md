# Nieves: fractura localizada por celdas

```powershell
.\tools\launchers\nieves\NievesCeldas.cmd --fracture-seed 21
```

Mira el lado izquierdo del muro del refugio a media altura y pulsa
**R**. Primero ceden las uniones del muro. La pieza alcanzada que se
acaba de soltar se corta en celdas irregulares; cada celda es una malla
cerrada y un cuerpo distinto. Apuntar a otro lugar cambia dónde nacen
las celdas. **P** mueve los escombros sueltos, **B** reconstruye y **F8**
enciende la linterna.

La idea toma de [Voronoi Fracture de SideFX](https://www.sidefx.com/docs/houdini/nodes/sop/voronoifracture.html)
la separación por puntos de una pieza y el tratamiento de sus caras
interiores. En PlusD los puntos se concentran cerca del contacto,
cada bisectriz corta los polígonos del sólido y se comprueban tanto el
cierre como la conservación de volumen antes de activar los cuerpos.
Ladrillo usa cuatro celdas, piedra cinco y madera tres, más alargadas
siguiendo la veta. Vulkan dibuja los fragmentos y sus caras expuestas;
el corte y la física se resuelven en CPU.

## Comparación sin polvo

```powershell
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -Collapse -Seed 21 -Hit left -First 12 -Last 12 -NoParticles
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -Collapse -Cells -Seed 21 -Hit left -First 12 -Last 12 -NoParticles
```

La primera corrida muestra el corte de referencia en dos, la segunda
las celdas oblicuas. El registro incluye el número de caras oblicuas, los puntos generadores,
el volumen y los IDs. Las
cajas amplias de dos celdas pueden cruzarse sin que las piezas reales
se invadan: la colisión hace una segunda prueba sobre sus contornos
convexos extruidos. Al asentarse, las piezas pueden dormir y volver
a moverse como el resto de ruinas.

Es un módulo concreto del laboratorio, no un sustituto de Houdini:
la fractura es local a una pieza convexa cerrada, el patrón vive en el
plano del muro, el colisionador es un prisma y el giro sigue sobre
un eje. Si el recorte no pasa la validación o no hay presupuesto de
cuerpos, el muro deja caer la pieza original sin crear fragmentos inválidos.

Prueba integrada: `pwsh -NoProfile -File tools/validation/nieves-physics/nieves-cells.ps1`.
En la RTX 3060 a 1600×900, el recorrido con la semilla 7 atravesó
el hueco con cuatro prismas nuevos. Registró 13,98 ms de p95 y
13,97 ms en el cuadro de impacto. Es una prueba localizada, no un
presupuesto para fracturar varios edificios.
