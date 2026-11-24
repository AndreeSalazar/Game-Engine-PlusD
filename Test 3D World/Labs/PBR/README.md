# Carta PBR de Terreno calido

Escena de referencia independiente con cuatro esferas del mismo tamaño bajo la misma luz. De izquierda a derecha hay madera, ladrillo, metal y una superficie dieléctrica lisa de referencia para vidrio. Las etiquetas, las esferas y los pedestales son contenido original generado con `tools/make-pbr-chart.py`.

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend dx12 -Project 'Test 3D World/Labs/PBR'
```

| Muestra | Metalicidad | Rugosidad de referencia |
| --- | --- | --- |
| Madera | 0 | 0,57 con variación de veta |
| Ladrillo | 0 | 0,82 con variación en juntas |
| Metal | 1 | 0,28 |
| Vidrio opaco | 0 | 0,10 |

Cada esfera usa su mapa lineal de rugosidad y metalicidad en los canales verde y azul. La muestra de vidrio solo evalúa el brillo superficial. Para comprobar el resultado, empieza desde el punto inicial, desplázate hacia un lado y compara forma, ancho y movimiento de los brillos manteniendo la iluminación igual.

La carta separa la prueba de material de la decoración del distrito. Después se usará para evaluar la iluminación de entorno y el contacto de las sombras con el suelo. La transmisión y refracción del vidrio quedan para su propio corte.
