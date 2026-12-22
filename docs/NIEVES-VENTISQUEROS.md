# Ventisqueros: acumulación por terreno en Nieves

```powershell
.\tools\launchers\nieves\NievesVentisca.cmd --forecast 17
.\tools\launchers\nieves\NievesVentisca.cmd --forecast 17 --snow-drifts-off
```

La ventisca ahora afecta al material fuera del sendero. Se nota en la roca que queda
expuesta a barlovento y en la nieve que se acumula en hondonadas y detrás del refugio.
La dosis de nieve reciente levanta visualmente los depósitos, sin descongelar,
simular ni mover la colisión del terreno. El viento tiene una dirección dominante;
no es una simulación de fluidos ni conserva masa de nieve.

- En cada sector, una retícula con pasos de 4 m toma alturas del terreno real.
  Usa concavidad, pendiente y la altura del terreno a barlovento para
  estimar depósito y erosión. La muestra de abrigo usa los obstáculos existentes.
- La retícula se desecha después de transferir esas dos máscaras a canales libres
  de cada vértice, sin buffers nuevos, cambios de LOD, triángulos nuevos ni trabajo
  adicional por cuadro en CPU. El shader usa relieve de material, no una malla
  alta. Se atenúa el efecto alrededor de la cubierta profunda y la ruta compactada.
- El campo depende de coordenadas del mundo: la misma posición obtiene el mismo
  resultado al coincidir dos ventanas de terreno. El clima sí cambia su aspecto.
  Las huellas locales y sus pruebas siguen usando su geometría independiente.

Validación en Vulkan nativo:

```powershell
pwsh -NoProfile -File tools/validation/nieves-snow/nieves-ventisqueros.ps1 -Perf
pwsh -NoProfile -File tools/validation/nieves-snow/nieves-costura-nieve.ps1 -Drifts -SkipBuild
```

Las fotos comparan exactamente la misma cámara y tiempo de clima, sin copos ni nube
de nieve a ras del suelo para no contaminar la prueba. La carga vistosa se mantiene
en el lanzador normal. El pase de escena mide el coste de material, no el cuadro
completo. En una prueba corta y fija a 1600 × 900 (RTX 3060), las dos lecturas
del pase de escena con el efecto activo fueron 4,95–4,99 ms, frente a 4,79–5,07 ms
con el efecto apagado. La retícula de 11.236 entradas tardó 4,24 ms al prepararse
un sector, sin contar el empaquetado de vértices. La analogía visual es el [transporte de nieve de WSL/SLF](https://www.slf.ch/en/snow/snowpack/snow-transport/):
el viento arrastra nieve de crestas a hondonadas y laderas protegidas.
