# Nieves: rellenar una huella con la ventisca

```powershell
.\tools\launchers\nieves\NievesNieveProfunda.cmd --weather-demo
```

Deja unas pisadas en la cubierta antes de que la nevada suba. La nieve que se deposita después de cada paso levanta el fondo del hueco, primero en el lado que recibe el viento. Al seguir acumulándose, se pierde la definición de la suela, baja el reborde y reaparece el terreno visual que existía antes. La nevada anterior a una pisada nueva no rellena esa pisada por adelantado. La capa puede derretirse en el frente, pero el historial de depósito no se rebobina para reabrir una huella.

El modelo usa la pendiente, las depresiones pequeñas, la compactación del sendero y la protección contra el viento que da la caja del refugio. El abrigo bloquea el aporte lateral de nieve, pero deja una fracción de caída vertical. Los huecos retienen más; una pendiente o una convexidad retiene menos. Se calcula la retención una vez al pisar. Se mantienen las 16 marcas activas de GPU y se agregan 64 bytes al bloque ya existente para el relleno en metros. No se agrega simulación por copo ni se toca la colisión.

## Prueba con cámara fija

```powershell
pwsh -NoProfile -File tools/validation/nieves-lighting/nieves-relleno.ps1
```

Compara las dos ubicaciones a 0, 18 y 64 s del frente contra una toma sin marcas. El diagnóstico coloca temporalmente la misma cubierta cerca del refugio y congela cámara, iluminación y clima visual; solo cambia el depósito acumulado. En el claro la huella vuelve a la nieve intacta; al final todavía se reconoce la marca junto al refugio. Los milímetros son del modelo del juego, no una predicción física. Para ver el viento que transporta ese depósito en vivo, usa [Nieves: ventisca](NIEVES-VENTISCA.md).

El frente registra el depósito a 10 Hz; no crece si repites un cuadro y no depende de los FPS. El modelo trata las huellas visuales de botas y no simula ventisqueros de gran escala, el deslizamiento del jugador ni el peso de la nieve sobre los edificios. Fuera de las teselas instrumentadas no hay un relieve geométrico generalizado.
