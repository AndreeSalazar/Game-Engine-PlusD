# Nieves: volumen de nieve cercano

```powershell
.\tools\NievesVentisca.cmd --forecast 17
.\tools\NievesVentisca.cmd --forecast 17 --snow-banks-off
```

El refugio y el relé tienen dos depósitos generados cerca de cada hito. Las
crestas desiguales, el lado corto a barlovento y la cola larga a sotavento
se forman con el perfil de terreno y la retención del material. No dependen
de la cámara para colocarse ni se generan texturas de mayor resolución.
Las zonas apartadas conservan la acumulación visual anterior.

- Rust construye la malla al entrar en el sector. Los bordes se entierran para
  unirla con el piso, y el aporte baja en el sendero y junto a las huellas profundas.
- Vulkan anima el espesor y la normal con la nieve reciente, tanto en la escena
  como en las sombras. El volumen se atenúa entre 15 y 27 m de la cámara.
  Fuera de 29 m de los límites de los depósitos se omite la capa en ambos pases.
- Solo un sector tiene sus montículos en la GPU: 1.702 vértices, 3.168 triángulos
  y 153.752 bytes de vértices e índices (unos 150 KiB), sin texturas nuevas.
  La capa sigue residente cuando se omite. No se modifica el suelo de colisión.

```powershell
pwsh -NoProfile -File tools/validation/nieves-volumen.ps1 -Perf
pwsh -NoProfile -File tools/validation/nieves-costura-nieve.ps1 -Drifts -Banks -SkipBuild
```

La comparación congela el frente, la cámara y la animación de los abetos.
Lejos salieron PNG idénticos y cero triángulos de la capa. Cerca, el depósito
principal alcanzó 43 cm geométricos sobre el suelo. Rust preparó la malla del
refugio en 0,23 ms, sin contar la transferencia. En la prueba corta a 1600 × 900
en RTX 3060, escena y sombras costaron 13,03–13,24 ms con la capa frente a
12,91–13,35 ms sin ella. Los rangos se solaparon; no es un benchmark de cuadro completo.
