# Carta de campo del refugio

Mira el papel sobre la mesa y pulsa **F**. **F** o **Esc** cierran la carta
sin mover al jugador ni cruzar el portal. La carta muestra dos esquemas:
refugio a marco de cruce, y punto de llegada a relé. El punto de llegada
corresponde al lugar donde reaparece el jugador, que no es el centro
del marco. Los segmentos indican rumbo, no un sendero libre de obstáculos.

Los puntos provienen de la escena, del mismo punto de llegada que usa
el cruce y de la posición real de `Rele.glb`. La vista de lectura reutiliza
la composición Vulkan y añade 32 bytes al uniforme existente, sin nuevas
texturas ni pases. El paquete solo se sube al abrir o cerrar la vista.

Regresión: `pwsh -File tools/validation/nieves-world/nieves-refuge-map.ps1`.
