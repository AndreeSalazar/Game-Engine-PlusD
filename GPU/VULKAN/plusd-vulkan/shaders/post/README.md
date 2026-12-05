# post · transformación de salida

## Contrato actual

`scene/compose.frag` compone la escena HDR, la exposición, el bloom espacial y,
si F9 está activo, llama a `curva-filmica.glsl`. La imagen HDR de trabajo usa
`R16G16B16A16_SFLOAT`; la swapchain selecciona formato sRGB cuando el driver lo
ofrece y codifica la salida lineal en presentación.

## Archivos

| Archivo | Consumidor | Función |
| --- | --- | --- |
| `curva-filmica.glsl` | `scene/compose.frag` | Curva fílmica ajustada tipo ACES para altas luces HDR. |

## Estado

- F9 alterna entre la salida lineal y la curva fílmica.
- El bloom actual se acumula antes de la transformación, en luz lineal.
- La integración de esta curva no crea un pase Vulkan separado: composición,
  reflejos y efectos de espacio de pantalla comparten el pase `compose`.

## Siguiente arquitectura

Una cadena de post separada requiere que `frame/` posea y redimensione sus
attachments HDR y que `pipeline/` describa sus lecturas, escrituras y barreras.
La siguiente etapa visual es una pirámide de bloom a resolución reducida; debe
medirse frente al halo actual antes de sustituirlo. Cada pase documenta formato,
subrecursos, sincronización, coste GPU y comportamiento al redimensionar.
