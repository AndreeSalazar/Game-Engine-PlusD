# Nieves: impacto por capas

El muro GLB conserva la malla horneada y sus colisiones. Al soltarse un
fragmento, Vulkan cambia su malla por una variante con cortes diagonales
reales. Se prepara al cargar el sector y se sube al estrenarse, no se
recorta en cada fotograma. El material decide cuántos bordes se cortan,
su profundidad y el color que queda expuesto. No cambia la caja física.

El golpe emite hasta 224 candidatos en GPU: 64 esquirlas o fibras con
trayectoria y rebote analíticos, 112 partículas suspendidas y 48 motas
bajas que aparecen con retraso. Son partículas de mundo, no de pantalla:
el búfer de profundidad bloquea las que quedan detrás de superficies.
No son 224 cuerpos rígidos ni 224 partículas visibles todo el tiempo.
El suelo usado para el rebote visual es una aproximación local; las
piezas grandes siguen usando la colisión real de PlusD.

## Ver y medir

Desde la raíz, para jugar:

```powershell
.\tools\launchers\nieves\NievesVulkanFractura.cmd --fracture-wall
```

Desde la raíz, para exportar cada cuadro:

```powershell
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -First 0 -Last 30
```

El resultado está en `target/nieves-impacto/<fecha>/`, con PNG numerados
y `timeline.jsonl`: instante, uniones rotas, contactos acumulados,
presupuesto de partículas y posición de cada pieza con ID estable.
El cuadro 0 es el instante de liberación; cada cuadro posterior avanza
dos ticks de 120 Hz. Es una reproducción de cámara fija y no modifica
el límite ni el paso físico del juego.

`-Step 6` guarda solo muestras. `-Seed`, `-Hit` y `-Power` comparan [variantes del impacto](NIEVES-PROCEDURAL.md). `-NoParticles` apaga los efectos GPU.
`-Flat` conserva las piezas importadas sin el desconchado diagonal.
Ambos permiten comparar el mismo impacto sin cambiar los contactos.
`pwsh -NoProfile -File tools/validation/nieves-physics/nieves-impact.ps1` compara
las capas por separado y comprueba que repetir un cuadro da los mismos datos.
