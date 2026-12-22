# Nieves: nieve arrastrada a ras del piso

```powershell
.\tools\launchers\nieves\NievesVentisca.cmd --forecast 17
```

La ventisca tiene dos capas distintas: copos que caen del cielo y lenguas de polvo que el viento arrastra sobre el terreno. La segunda no consiste en hacer más opacos todos los copos. Usa una rejilla de altura de 17 × 17 muestras del sector activo y seis muestras ópticas por rayo, acotadas por la profundidad real de la escena. Pierde densidad con la elevación, cae con la humedad y pierde empuje al quedar detrás del refugio. El sonido ambiente responde a la velocidad del viento y a la misma zona de abrigo, con una transición suave del mezclador. Las pisadas conservan su volumen. No simula granos individuales ni una ventisca mundial.

El lanzador activa `--ground-snow` y viento 2,4. Se puede añadir `--ground-snow-off` para quitar solo la capa baja, sin apagar los copos ni cambiar la simulación. Con el viento fuerte de referencia (12,5 m/s), el ambiente pasa de ganancia 1,68 en zona abierta a 0,286 al abrigo. Son factores internos del canal de viento, no una medición acústica del entorno real.

```powershell
pwsh -NoProfile -File tools/validation/nieves-snow/nieves-ras-del-suelo.ps1 -Sound
```

La comprobación captura las dos posiciones con y sin la capa baja, a la misma hora y sin copos cayendo, y verifica audio nativo en una caminata. Se comparan solo zonas equivalentes cerca de la cámara: 15.672 muestras cambiaron en el claro frente a 3.648 al abrigo. La región de control en el cielo no cambió. En cuatro pasadas de 180 cuadros a 1600 × 900 en una RTX 3060, con copos densos y cámara fija, esta capa añadió ~0,27 ms al pase GPU de composición. La caminata con sonido terminó 36 voces sin descartes ni errores del dispositivo.

## Referencias

- [National Weather Service: ground blizzard](https://www.weather.gov/abr/blizzardrecap). Separar la nieve ya depositada que el viento levanta y la visibilidad reducida cerca del suelo.
- [Ubisoft: cómo el clima cambia la experiencia en The Division](https://news.ubisoft.com/en-us/article/5lyrAYaViaypOrsIj8DX9Z/the-division-how-weather-and-lighting-affect-your-experience). Priorizar la legibilidad y el contraste al pasar de exposición a refugio.
- [Santa Monica Studio en GDC: Reinventing the Wheel for Snow Rendering](https://www.gdcvault.com/play/1028917). Referencia para tratar la nieve del terreno como parte de la escena, no como un filtro de cámara. La implementación de PlusD es propia.
