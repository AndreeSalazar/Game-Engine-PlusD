# Carta PBR de Terreno calido

Escena de referencia independiente con cuatro esferas del mismo tamaño bajo la misma luz. De izquierda a derecha hay madera, ladrillo, metal y una superficie dieléctrica lisa de referencia para vidrio. Las etiquetas, las esferas y los pedestales son contenido original generado con `Construcción para blender/Python/Entornos/make-pbr-chart.py`.

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend dx12 -Project 'projects/Test 3D World/Labs/PBR'
```

| Muestra | Metalicidad | Rugosidad de referencia |
| --- | --- | --- |
| Madera | 0 | 0,57 con variación de veta |
| Ladrillo | 0 | 0,82 con variación en juntas |
| Metal | 1 | 0,28 |
| Vidrio opaco | 0 | 0,10 |

Cada esfera usa su mapa lineal de rugosidad y metalicidad en los canales verde y azul. La madera y el ladrillo añaden color y normales a partir de un relieve procedural. El material PBR refleja un cielo analítico con horizonte y relleno del suelo. Al subir la rugosidad, se difumina el horizonte. La muestra de vidrio evalúa el brillo superficial en una esfera opaca.

Para comprobar el resultado, desplázate hacia un lado, observa el horizonte reflejado en el metal y después mira la madera y el ladrillo de cerca. La transmisión y refracción del vidrio, los reflejos de objetos de la escena y las sombras de contacto quedan para sus propios cortes.
