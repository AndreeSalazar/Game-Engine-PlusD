# Nieves: nieve fresca, compactada y costra

```powershell
.\tools\launchers\nieves\NievesNieveProfunda.cmd
.\tools\launchers\nieves\NievesNieveProfunda.cmd --snow-surface powder
.\tools\launchers\nieves\NievesNieveProfunda.cmd --snow-surface crust
```

El modo automático toma la compactación del sendero, una variación continua por posición y la nieve reciente del frente. La costra es un perfil de respuesta visual y sonora, no simulación térmica de hielo. No modifica la altura de colisión ni el movimiento del jugador. Los modos `powder` y `crust` son controles que fuerzan extremos comparables. En `--weather-demo` la nieve nueva ablanda la superficie para los pasos siguientes.

- **Huella**: se guarda la dureza al pisar junto con la dirección y la presión. La roca y el escombro conservan su propio formato; no se agranda el paquete de 16 contactos de Vulkan. Un paso más duro que coincide con otro no rellena el hundimiento anterior. Con la misma bota y presión, el control de costra reduce el término de hundimiento en ~71 % respecto al de polvo, antes de atenuación por envejecimiento, compactación y espesor.
- **Polvo**: la costra emite menos partículas y más pequeñas. El límite por paso baja de 34 a 7 candidatos en las dos pruebas, sin simular cada grano en CPU.
- **Sonido**: tres bancos procedurales de tres variantes. El polvo tiene cola apagada, la nieve pisada cruje y la costra tiene un chasquido corto y más agudo. Se usa una sola voz por paso, con el mezclador ya existente.

## Repetir la prueba

```powershell
pwsh -NoProfile -File tools/validation/nieves-snow/nieves-superficies.ps1
pwsh -NoProfile -File tools/validation/nieves-snow/nieves-superficies.ps1 -Tour
```

El script captura las mismas nueve pisadas con la cámara inmóvil, compara el suelo y una zona de control fuera de las huellas, y exporta un WAV con tres pasos en polvo seguidos por tres en costra. El WAV sale de los clips y mezclador del juego, sin reproducción por el dispositivo durante el export. `-Tour` prueba también los bancos de sonido y el dispositivo en la ruta refugio–torre. Las muestras y registros quedan en `target/nieves-superficies`.

Queda pendiente el deslizamiento real y cómo el viento rellena de forma no uniforme las huellas según exposición y abrigo, además de llevar la cubierta más allá de las teselas locales.
