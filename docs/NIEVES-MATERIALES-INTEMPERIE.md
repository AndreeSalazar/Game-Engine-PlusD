# Nieves: materiales de intemperie

El plano cercano del porche conserva el mismo encuadre, luz y exposición. La diferencia
está en las superficies, no en una capa nueva de iluminación.

- Cristales: la escarcha arranca desde el marco con mayor acumulación en el borde bajo;
  varía en coordenadas del vidrio, mientras que el ángulo de vista afecta su reflejo.
- Puerta: lamas, vetas, manchas de humedad y herrajes mates. La textura se evalúa en
  la pose de reposo, antes del giro, así que acompaña a la hoja al abrirse.
- Fachada y nieve: cambia el tono de las fibras y juntas expuestas; el microrrelieve
  de nieve se atenúa cuando se hace subpíxel.
- Balizas: el capuchón pintado tiene biseles de geometría real; el emisor, su posición
  y el charco de luz no se mueven.

Se conserva el acabado de comparación con `--practical-flat` (conserva la nueva
geometría de los capuchones, pero no los materiales ajustados ni el efecto de luz).
No se añaden texturas, pases ni ray tracing.

Captura fija de validación en Vulkan (1600×900, EV fijo, sin bloom):

```powershell
cargo run --release --locked --no-default-features --features vulkan-preview --bin plusd-vulkan -- --nieves 'projects/Test 3D World/Labs/Nieves' --practical-shot porch --solar-hour 21.7 --forecast 17 --weather-dynamic --weather-at 86 --mute --capture target/porche.png
```

La misma prueba admite `beacon` en el refugio y `relay` en la torre. Los cinco
indicadores del control de franjas en la baliza coincidieron antes y después
del cambio de materiales.
