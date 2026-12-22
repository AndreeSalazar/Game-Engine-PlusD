# Nieves: integrar un escaneo con la nieve del suelo

Aplica por defecto a los cinco escaneos locales de nieve de Fab cuando se
renderiza el paseo pulido con materiales PBR en Vulkan nativo.

```powershell
.\tools\launchers\nieves\NievesRefugioFab.cmd --forecast 17
.\tools\launchers\nieves\NievesRefugioFab.cmd --forecast 17 --fab-contact-classic
```

El segundo comando usa el acabado anterior. `NievesRocaFab.cmd` también usa el
material nuevo mientras la roca está intacta; al fracturar, la acumulación del
suelo permanece fija y el movimiento de las piezas sigue igual.

## Qué hace

1. La altura del escaneo sobre el suelo se mide una vez al preparar el sector.
   Rust recupera el contorno a 6,3 cm del terreno: no se usa un círculo genérico.
   Una franja irregular de nieve de 72 radios se entierra en su borde exterior.
   Su altura baja sobre la senda y se alarga hacia sotavento.
2. La franja se dibuja con el material de nieve del terreno: no tiene otra
   textura ni una resolución separada. La base del escaneo mezcla albedo y
   rugosidad con la nieve y reduce un poco la iluminación ambiente justo en
   el contacto para reforzar el peso sin pintar una aureola oscura.
3. La superficie mantiene las UV y el normal map del GLB. El shader añade
   grano y poros en metros sobre tres proyecciones, filtrados por el tamaño
   del píxel. La costra y la roca expuesta no tienen la misma rugosidad.

Son hasta 864 triángulos adicionales por escaneo, una vez por sector. No hay
mapas nuevos, pases extra, edición de los GLB, ni cambios de colisión. No es
una implementación general de Runtime Virtual Textures o de sombras de contacto.

## Prueba A/B

```powershell
.\tools\validation\nieves-world\nieves-fab-contact.ps1
```

Se fijan cámara, tiempo y clima para comparar el montículo del sendero y el
de la entrada (Vulkan con validación). El reporte cuenta triángulos y muestras
de píxeles que cambiaron. La preparación que muestra incluye el armado del
lote de props; no es un tiempo de cuadro. El guion
`nieves-fab-fracture.ps1` comprueba que la variante destructible siga
produciendo cortes distintos y reproducibles.
