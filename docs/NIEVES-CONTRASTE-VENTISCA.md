# Nieves: contraste dinámico de ventisca

Con noche y nieve intensa, la luz del porche dibuja un pozo ámbar en la
entrada, pero no se derrama hasta el fondo del valle. La neblina cálida usa
la altura del farol, el movimiento espacial del viento y la profundidad
de la escena, así que queda oculta por las superficies que están delante.
Los cristales bajan un poco de intensidad para que el acceso conserve la
prioridad. Las balizas siguen siendo cian, con su propio alcance.

En el refugio, el mismo clima refuerza el centro del haz del plafón hacia
la radio, reduce el derrame lateral y deja menos bruma a ras de suelo. El
brillo de la madera conserva la caída suave del ajuste anterior. No se
añade ray tracing, un pase de posprocesado ni aumento de bloom.

La mezcla se desvanece cuando amanece o baja la nevada. El control
`--storm-art-flat` desactiva solo esta respuesta, no las luces ni los
ajustes del vidrio y del piso. Prueba desde la raíz:

```powershell
.\tools\launchers\nieves\NievesNoche.cmd --solar-hour 22.2 --forecast 17 --weather-at 86
```

Quita `--weather-at 86` si quieres que el tiempo avance. El relé sigue
siendo necesario para encender el plafón. La comparación reproducible
`.\tools\validation\nieves-snow\nieves-storm-contrast.ps1` usa exposición fija,
sin bloom y con una comprobación adicional en calma.
