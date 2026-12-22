# Nieves: volumen de nieve cercano

```powershell
.\tools\launchers\nieves\NievesVentisca.cmd --forecast 17
.\tools\launchers\nieves\NievesVentisca.cmd --forecast 17 --snow-banks-off
.\tools\launchers\nieves\NievesVentisca.cmd --forecast 17 --snow-banks-classic
```

El refugio y el relé tienen dos depósitos generados cerca de cada hito. Las
crestas desiguales, el lado corto a barlovento y la cola larga a sotavento
se forman con el perfil de terreno y la retención del material. No dependen
de la cámara para colocarse ni se generan texturas de mayor resolución.
Las zonas apartadas conservan la acumulación visual anterior.

- Rust construye la malla al entrar en el sector. En el acabado por defecto
  hay crestas desiguales, una falda baja con lóbulos y el mismo material del piso
  al pie. Reutiliza canales del vértice para la compactación, el depósito y la
  erosión, sin modificar el tamaño del vértice. Los bordes siguen enterrados;
  el perfil llega casi tangente al suelo en vez de rematar con una arista.
- El polvo grueso cambia la normal en tres escalas. El shader filtra el grano
  que no alcanza a verse, mezcla la rugosidad del polvo por espesor y reduce el
  reflejo brillante de la cresta. `--snow-banks-classic` restaura el perfil y
  el material anterior, no solo el color.
- Vulkan anima el espesor y la normal con la nieve reciente, tanto en la escena
  como en las sombras. El volumen se atenúa entre 15 y 27 m de la cámara.
  Fuera de 29 m de los límites de los depósitos se omite la capa en ambos pases.
- Solo un sector tiene sus montículos en la GPU: 1.702 vértices, 3.168 triángulos
  y 153.752 bytes de vértices e índices (unos 150 KiB), sin texturas nuevas.
  La capa sigue residente cuando se omite. No se modifica el suelo de colisión.

```powershell
pwsh -NoProfile -File tools/validation/nieves-physics/nieves-volumen.ps1 -Perf
pwsh -NoProfile -File tools/validation/nieves-snow/nieves-costura-nieve.ps1 -Drifts -Banks -SkipBuild
```

La comparación congela el frente, la cámara y la animación de los abetos.
Compara tres acabados cerca (sin montículo, clásico y polvo) y exige que el
acabado se descarte en la toma lejana. El modo `-Perf` alterna clásico y
polvo para medir escena y sombras, no el cuadro completo. A 1600 × 900
en RTX 3060, los promedios de cada ejecución corta fueron 13,58 y 14,09 ms
para el clásico, y 13,89 y 13,84 ms para el acabado de polvo. Lejos, los PNG
con y sin los montículos fueron idénticos. El nuevo perfil midió 46 cm de
relieve máximo y no cambió los 153.752 bytes de geometría.
