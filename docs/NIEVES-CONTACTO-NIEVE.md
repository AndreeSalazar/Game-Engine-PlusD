# Nieves: nieve de contacto

La mejora vive en los materiales del renderer Vulkan, no en el posprocesado. En el modo pulido se activa por defecto. **F1** alterna la mejora desde la misma cámara; `--snow-contact-off` arranca con el control anterior.

```powershell
.\tools\launchers\nieves\NievesVulkan.cmd
```

- **Suelo y bases:** los mismos sellos de contacto marcan un núcleo más oscuro junto a troncos, balizas y al refugio. La dirección del viento desplaza la acumulación clara a un lado. Al borde del camino aparece un borde más claro y queda más compactado el paso central.
- **Elementos:** los mapas de los objetos conservan su material y reciben polvo visual en superficies con orientación hacia arriba, no en paredes, caras inferiores ni metales. El techo y los apoyos conectan con el suelo sin un filtro global de color.
- **Nieve en contacto:** conserva huellas y marcas de caída de la ruina. Los cambios de brillo, rugosidad y normal son de superficie. Esta capa no eleva el terreno ni cambia la colisión. El modo separado de [nieve profunda](NIEVES-NIEVE-PROFUNDA.md) deforma la cubierta visual en 3D.

La rejilla que ya existía limita cada consulta a ocho sellos; se reutiliza para el material, sin un pase de pantalla ni una textura adicional. Se añadieron 16 bytes al bloque de parámetros sincronizado, no nuevas asignaciones por cuadro. La versión sin mejora conserva el material de control para comparar resultados.

## Comparación

```powershell
pwsh -NoProfile -File tools/validation/nieves-snow/nieves-contacto-nieve.ps1
```

Misma cámara, resolución, luz y clima fijo, sin copos que alteren el resultado. Se compara una zona de cielo que no debería cambiar, el suelo, una base de pino y la fachada. El control no es otro perfil de iluminación. Los PNG y el resumen quedan bajo `target/nieves-contacto`.

Referencia artística: el equipo de Santa Monica subrayó el contraste entre un mundo frío que debe sentirse hostil y los elementos cálidos en su [dirección artística de God of War](https://blog.playstation.com/2017/06/23/god-of-war-how-santa-monica-studio-defined-the-games-norse-direction/). Su [presentación de render de Ragnarök](https://media.gdcvault.com/gdc2023/Slides/Rendering_God_Of_McAuley_Stephen.pdf#page=15) explica que buscaban que la nieve reaccionara al mundo. En Nieves se aplicó esa idea al contraste entre sendero, refugio y nieve acumulada; no se reproduce la deformación geométrica de Ragnarök.
