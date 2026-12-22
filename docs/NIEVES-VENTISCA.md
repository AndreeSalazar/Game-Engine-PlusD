# Nieves: ventisca visible y regulable

```powershell
.\tools\launchers\nieves\NievesVentisca.cmd
```

Lanza la cubierta profunda con un [frente continuo y una semilla distinta al iniciar](NIEVES-FRENTES.md), hasta el máximo de detalle de copos (`--snow-load 3`) y viento fuerte (`--wind-scale 2.4`). También activa la [nieve arrastrada a ras del suelo](NIEVES-RAS-DEL-SUELO.md) y los [ventisqueros según el terreno](NIEVES-VENTISQUEROS.md), con [volumen real cerca de los hitos](NIEVES-VOLUMEN.md). Espera a que entre la ráfaga. Para recuperar el patrón fijo de 64 segundos (fase fuerte alrededor de los segundos 14 a 23), usa el lanzador de nieve profunda con `--weather-demo`. Sin `--snow-off` se ven los copos en vivo; las pruebas anteriores de relleno los apagaban deliberadamente para comparar el suelo.

Para regular los controles por separado:

```powershell
.\tools\launchers\nieves\NievesNieveProfunda.cmd --weather-demo --snow-load 1 --wind-scale 0.5
.\tools\launchers\nieves\NievesNieveProfunda.cmd --weather-demo --snow-load 2 --wind-scale 1.4
```

- `--snow-load 1..4`: presupuesto visual. El frente abre más posiciones de copos al subir la intensidad, hasta 64 por celda. El límite total es 46.656 candidatos antes de descartar los que quedan lejos, fuera de vista o protegidos. El control no crea masa ni cambia el relleno.
- `--wind-scale 0.5..3`: cambia la velocidad del viento, no la tasa de nieve que cae del cielo. Una parte del aporte a las huellas viene del transporte lateral y se ajusta de manera acotada. La pendiente, el sendero y la protección del refugio siguen modulando cuánto queda.
- Los copos grandes y finos tienen distintas velocidades de caída y distinto arrastre. La CPU integra la trayectoria del viento por pasos de clima; Vulkan la usa tanto para mover los copos en el mundo como para orientar sus estelas. No se atan a la cámara ni se simula un objeto por copo en CPU.

## Validación

```powershell
pwsh -NoProfile -File tools/validation/nieves-snow/nieves-ventisca.ps1 -Perf
```

A los 22 s, los controles ensayados de viento dan aproximadamente 2,65 y 10,58 m/s con la misma intensidad de nevada. A viento fijo, la opción densa duplica los candidatos con respecto a la base. La prueba cuenta muestras de copos sobre el mismo cielo, usando una captura sin copos como control. `-Perf` mide sólo el pase GPU de composición que contiene los copos (también incluye composición e historial), no promete una tasa de cuadros mínima. En RTX 3060 a 1600 × 900, la composición midió 1,73–1,74 ms con carga base y 1,87–1,91 ms con carga densa, sin capas de validación. En el recorte del cielo las muestras de copos pasaron de 626 a 1.275.
