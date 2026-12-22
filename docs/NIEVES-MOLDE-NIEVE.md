# Depósitos de nieve moldeados a partir de un GLB

```powershell
.\tools\launchers\nieves\NievesRefugioFab.cmd --forecast 17
.\tools\launchers\nieves\NievesRefugioFab.cmd --forecast 17 --snow-mold-seed 83
```

El modo Fab usa la geometría de `EntradaNieveFab.glb` (Snow Clump) como molde.
El archivo original, la roca que se fractura y el montículo decorativo de la
escalera quedan como estaban. Para comparar, añade `--snow-mold-off`.
La disposición actual continua está descrita en [NIEVES-SOTAVENTO.md](NIEVES-SOTAVENTO.md).
Usa `--snow-mold-islands` para recuperar los montículos aislados del prototipo descrito abajo.

Rust proyecta el perfil superior del escaneo en una cuadrícula de 33×33. No
copia las UV, las texturas ni los triángulos del modelo. Combina muestras del
perfil, suaviza el corte y varía orientación, ancho, altura y forma con una
semilla. Ocho puntos de acumulación rodean el refugio fuera de la escalera;
la función de la senda y el límite de nieve profunda atenúan o descartan los
que solaparían otra zona. El borde se adapta y se entierra en el terreno.

Vulkan usa el material de nieve del terreno y aumenta el espesor visual según
la deposición de la nevada. El mismo cálculo afecta al pase de sombras. No
hay nuevas texturas, colisionadores, subidas de malla cada cuadro ni copia
del escaneo en el repositorio. Los montículos solo se generan en el sector
de refugio y su forma se reproduce al volver con la misma semilla.

```powershell
.\tools\validation\nieves-snow\nieves-snow-mold.ps1
```

El guion congela cámara y clima, compara apagado/encendido, comprueba que
dos semillas cambian el contorno y que repetir una semilla reproduce su
firma. Registra el presupuesto de vértices y triángulos y el coste CPU de
muestrear y colocar los depósitos, excluyendo el envío a GPU.
