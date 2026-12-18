# Nieves: nieve profunda con relieve real

```powershell
.\tools\NievesNieveProfunda.cmd
```

Camina entre el punto de aparición y el portal del refugio. **F2** alterna entre las mismas marcas dibujadas en una superficie plana y una superficie que se hunde y levanta nieve. **F1** sigue controlando la apariencia de nieve de contacto; son dos capas independientes.

En cada sector hay una cubierta visual de 6 × 9 m. Solo se mantiene cargada la del sector activo. Tiene un borde suave y una malla de 3,125 cm en el corredor central (6,25 cm en X hacia las orillas). La GPU toma las huellas de botas y los contactos de restos disponibles, hunde los vértices y levanta nieve en el borde. El contorno de la bota es más estrecho en el talón. El mismo desplazamiento se usa para dibujar y proyectar sombras. La nevada reciente suaviza las huellas; el mismo buffer acotado de 16 marcas sigue administrando su aparición y desaparición.

El límite visual antes de atenuación es de 10,8 cm de hundimiento y 2,9 cm de reborde. En el sendero pisado es menor. No es altura de colisión, no cubre todo el mapa y no guarda huellas entre partidas. El modo se activa explícitamente para medir el costo antes de ampliar su alcance.

## Validación y comparación

```powershell
pwsh -NoProfile -File tools/validation/nieves-nieve-profunda.ps1
```

Vulkan nativo captura la misma cámara baja y las mismas nueve huellas, con y sin geometría desplazada. La prueba conserva el paisaje de control y comprueba cambios localizados en las huellas. El paseo de prueba puede cruzar al otro sector para verificar el reemplazo de la cubierta.

Inspiración: [Reinventing the Wheel for Snow Rendering, Paolo Surricchio / Santa Monica Studio (GDC 2023)](https://www.gdcvault.com/play/1028917). La dirección es nieve que cambia de forma y responde al mundo, no copiar el solver ni afirmar equivalencia con Ragnarök. El siguiente paso es escalar el campo por teselas, mantener marcas durante recorridos largos y medir la carga de GPU antes de cubrir el valle.
