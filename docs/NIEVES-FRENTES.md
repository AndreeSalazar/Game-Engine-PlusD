# Nieves: frente vivo y dos capas de nubes

```powershell
.\tools\launchers\nieves\NievesVentisca.cmd
.\tools\launchers\nieves\NievesVentisca.cmd --forecast 17
```

El lanzador usa clima continuo, no un bucle de 64 segundos. Cada inicio sin `--forecast` toma otra semilla. Una semilla elegida reproduce la misma sucesión mientras se mantiene la misma configuración. Los frentes tienen entradas, picos, salidas y pausas de distinta duración, y pueden solaparse. La intensidad alimenta las rachas, los copos, la visibilidad y la cobertura nubosa; al cruzar el portal no se reinicia el clima. El modelo sigue siendo procedural, no una predicción meteorológica.

- **Capa baja**: volumen de tormenta a 230–650 m, guiado por el viento del frente. La iluminación del terreno proyecta el mismo campo en dirección al sol.
- **Capa alta**: velo más fino, muestreado a 1.240 m con deriva propia en otra dirección. No es una segunda marcha volumétrica.
- **Vista**: las nubes se calculan desde la posición y dirección del mundo en el pase de cielo de Nieves. No giran pegadas a la cámara. El clima altera cobertura y luz gradualmente, mientras el movimiento se integra en el reloj de clima. El cielo de Costa y el modo fijo de referencia siguen separados.

Si necesitas el caso fijo anterior, usa `./tools/launchers/nieves/NievesNieveProfunda.cmd --weather-demo`. Para reproducir una vista del modo continuo sin esperar:

```powershell
.\tools\launchers\nieves\NievesNieveProfunda.cmd --weather-dynamic --forecast 17 --weather-at 86 --sky-shot --capture .\target\nieves-segundo-86.png
pwsh -NoProfile -File tools/validation/nieves-snow/nieves-frentes.ps1
```

La prueba verifica en Vulkan las diferencias de cielo con otra semilla, después de 64 s y al desactivar solo la deriva de las nubes en la misma toma. También compara la misma semilla en dos ejecuciones. Se usan versiones sin copos para que los cambios medidos sean del cielo. En el recorte de 17.280 muestras, cambiar la semilla alteró 12.454; repetirla no alteró ninguna por encima del umbral. En una medición corta a 1600 × 900 en la RTX 3060 con el jugador quieto y sin copos, la composición pasó de ~1,70 a ~2,02 ms por cuadro.
