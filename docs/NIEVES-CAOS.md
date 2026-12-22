# Nieves Caos: cambiar el muro entero

```powershell
.\tools\launchers\nieves\NievesCaos.cmd
```

Acércate y apunta al muro, **R** lo rompe y **B** lo reconstruye como otra variante completa. Este modo elige una semilla de sesión si no la escribes, y la imprime en la consola. Las recetas recorren una bolsa barajada de seis siluetas (cresta, rampa, bajo, contrafuerte, pilar y punta) y otra de tres materiales (piedra, madera y ladrillo), sin repetición consecutiva. Cada reconstrucción cambia además el tamaño y la geometría de los fragmentos iniciales. Fijar `--fracture-material` conserva ese material, pero no la silueta. El golpe sigue siendo local y respeta la resistencia, la colisión y la forma real del fragmento.

Para volver a la misma secuencia, usa `--fracture-seed 21`. Si quieres guardar, usa una semilla explícita y una partida propia del modo:

```powershell
.\tools\launchers\nieves\NievesCaos.cmd --fracture-seed 21 --fracture-save .\target\nieves-caos.json
```

**F9** guarda; el cierre normal también. La partida guarda la variante de cada taller y, si existe una ruina, la geometría cortada y el estado físico. Reabrir no vuelve a tirar los dados. **F10** imprime la información de proximidad, el número de variante y los roles.

## Verificación

```powershell
pwsh -NoProfile -File tools/validation/nieves-physics/nieves-caos.ps1
```

Vulkan nativo captura seis derrumbes con la misma cámara, punto y cuadro; verifica seis siluetas, tres materiales y fractura volumétrica en los seis. Con semilla 21, un golpe idéntico desprendió 11 piezas del muro bajo de piedra, 22 de la rampa de madera y 34 del pilar de ladrillo. El recorrido de guardado carga la segunda receta, rompe el muro, guarda y ejerce la misma reconstrucción que la tecla B. Otro proceso comprueba que la partida todavía tiene la segunda receta, sus poses y juntas exactas, no la tercera que se generó después.
