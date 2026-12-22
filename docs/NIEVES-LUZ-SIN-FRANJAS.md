# Nieves: luz local sin franjas

Las franjas al lado del poste se reproducen con la vista fija `--practical-shot beacon`.
La AO amplia y el rebote disperso en pantalla repetían las siluetas sobre la luz
de la nieve. El ajuste vive en la composición compartida de los dos sectores;
ya no depende de una lista de materiales de la fachada.

- Conserva la AO corta y la luz de las fuentes en el mundo. El rebote en pantalla
  sigue disponible en su vista diagnóstica; no se elimina del render de otros proyectos.
- Todas las balizas con el acabado práctico comparten la misma caída suave, un
  apoyo localizado bajo el poste y menor saturación sobre la nieve. El difusor
  mantiene su propio color.
- No se agregan pases, mapas de sombras ni ray tracing.

Validación con Vulkan nativo, luz de servicio activa, ventisca 86, EV fijo y sin bloom:

```powershell
cargo build --release --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
.\tools\validation\nieves-lighting\nieves-beacon-light.ps1
```

En la toma de 1600×900, el salto horizontal medio del canal verde junto al poste
bajó de 0,47 a 0,24 a la izquierda y de 0,65 a 0,20 a la derecha (escala 0–255).
El difusor conservó su cromatismo y la diferencia rojo–azul en el ámbar del porche
se mantuvo en unos 65 niveles.
