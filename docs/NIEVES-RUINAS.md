# Nieves: variaciones y escombros en reposo

```powershell
.\tools\launchers\nieves\NievesDerrumbe.cmd
```

Sin una semilla numérica, la partida arranca con una semilla nueva. Los
muros cambian de silueta, ancho, altura y grosor antes de fracturarse.
Hay crestas, rampas, muros bajos y contrafuertes; cambian también la
distribución de piezas y, si no eliges uno, el material. **B** rehace
solo el muro activo con el siguiente patrón. **E** cambia de sector:
al regresar, el otro muro conserva su patrón, daños y escombros.

**R** rompe donde apuntas. Un fragmento separado se simula mientras
cae, gira o se desliza. Tras varios ticks apoyado y con velocidad baja,
entra en reposo: conserva su forma, pose y colisión, pero sale del paso
activo del solver. No se borra ni se convierte en decoración. **P**,
un golpe fuerte o perder el apoyo pueden volver a activarlo.

## Repetir una variante o medir el reposo

```powershell
.\tools\launchers\nieves\NievesDerrumbe.cmd --collapse-varied --fracture-seed 2026
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -Collapse -Varied -Seed 2026 -Generation 2 -First 24 -Last 24
pwsh -NoProfile -File tools/capture/NievesImpacto.ps1 -Collapse -Seed 7 -Hit left -First 600 -Last 600 -Wake
```

Una semilla numérica **sin** `--collapse-varied` preserva el laboratorio
normal, incluido el benchmark de la semilla 7. `--fracture-material wood`
(o `stone`, `brick`) fija el material sin fijar la silueta en modo
variado. La semilla de sesión aparece al arrancar para poder repetir
la secuencia de reconstrucciones.

El registro por cuadro distingue `attached`, `dynamic` y `resting`.
`-Wake` aplica el mismo impulso de **P** a una pieza en reposo y guarda
su pose antes y después de 12 ticks adicionales. Las ruinas duran en
la partida actual, no se guardan al cerrar el juego. La simulación es
reproducible para el mismo patrón y golpe; el azar cambia el escenario,
no las reglas de colisión.

Verificación: `pwsh -NoProfile -File tools/validation/nieves-physics/nieves-ruinas.ps1`.
En la prueba de ladrillo, 17 trozos dejaron de simularse y mantuvieron
la misma pose de 7 a 10 segundos. El empuje reactivó uno y lo desplazó
unos 22 cm en los siguientes 12 ticks. La caminata de la variante 2026
bordeó los escombros y reconstruyó el muro con el patrón siguiente.
