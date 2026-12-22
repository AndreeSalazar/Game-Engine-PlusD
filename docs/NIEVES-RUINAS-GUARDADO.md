# Guardar y restaurar una ruina de Nieves

Prueba, desde la raíz del repo:

```powershell
.\tools\launchers\nieves\NievesProximidad.cmd --fracture-seed 21 --fracture-save .\target\nieves-partida.json
```

Acércate al muro, apunta desde menos de 3 m y pulsa **R**. **F9** guarda en ese archivo; también se guarda al cerrar normalmente la ventana. Abre con el mismo comando para encontrar el derrumbe. **B** reconstruye el muro a propósito; al volver a guardar se elimina la ruina de este archivo. Sin `--fracture-save` se mantiene el modo de sesión, sin escritura. Usa un archivo nuevo para otra semilla o material. La carpeta padre debe existir.

El guardado conserva la variante volumétrica de cada taller y solo guarda geometría y física de los sectores modificados: malla cortada y caras interiores, estado de las juntas, posiciones y orientaciones, velocidades y apoyo del reposo. No guarda el polvo, las huellas de nieve, el clima ni la posición del jugador. Al abrir, recompone proxies convexos a partir del corte guardado y coloca las piezas en su pose; no simula el impacto de nuevo. Si estaban moviéndose, retoman la simulación al estar el taller cargado. Es un formato para los dos talleres de Nieves, no un guardado general de un mapa completo.

El formato `plusd.nieves-ruins.v1` comprueba escena, receta, física de materiales, ubicación y límites de geometría antes de instalar ambos sectores. Una partida incompatible o truncada se rechaza, no se reemplaza por un muro nuevo. La escritura usa un temporal exclusivo en la misma carpeta, sincroniza el contenido y sustituye el archivo al final. No soporta dos instancias escribiendo el mismo archivo. Todavía no se migra entre esquemas o recetas diferentes.

## Prueba reproducible en Vulkan

```powershell
pwsh -NoProfile -File tools/validation/nieves-physics/nieves-guardado-ruinas.ps1
```

El primer proceso recorre, derriba, deja dormir los restos y guarda en un archivo nuevo. Un segundo proceso reabre el archivo, instala los colliders, presenta el muro restaurado y compara la huella del estado físico, la malla y los límites de colisión **antes del primer paso de simulación**. La prueba también verifica que un cambio de semilla o un archivo truncado se rechacen sin modificar el contenido. La continuación de un resto en movimiento se verifica por separado paso a paso en el crate.
