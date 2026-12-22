# Nieves: roles físicos de los restos

```powershell
.\tools\launchers\nieves\NievesRestos.cmd --fracture-seed 21
```

Acércate al muro, apunta dentro de 3 m y pulsa **R**. Espera a que se asiente; **F10** imprime los roles y la variante de corte. **P** despierta un resto empujable; no puede mover uno fijo. Puedes añadir `--fracture-save .\target\nieves-restos.json` para guardar con **F9** o al cerrar.

**B** reconstruye el muro cuando no ocupas su espacio y avanza la variante volumétrica. El mismo punto y golpe ahora genera otro patrón de caras interiores. Un corte adicional en el mismo muro también incorpora el número de cortes aceptados. `--fracture-variation 0` o `1` fija la variante inicial para comparar; una partida existente restaura la que tenía. Esto varía el corte del fragmento afectado, no cambia el material, el muro intacto ni las reglas de fuerza. Para variar todo el muro, usa [Nieves Caos](NIEVES-CAOS.md). Para comparar a cámara fija: `pwsh -NoProfile -File tools/validation/nieves-physics/nieves-variacion.ps1`.

La malla, su pose y el ID no se modifican por cambiar de rol:

- **Activo:** integra mientras se mueve.
- **Dormido:** no se integra en reposo, pero reacciona al empuje o a la pérdida de apoyo.
- **Fijo:** conserva el proxy que bloquea al personaje y al resto de los cuerpos. No vuelve a moverse ni se vuelve a cortar.
- **Visual:** se sigue dibujando, pero no tiene proxy de contacto ni lo detectan las consultas de empuje, impacto o movimiento del jugador.
- **Unido:** sigue perteneciendo al muro intacto o al segmento que aún conserva sus apoyos.

El crate permite retirar solamente piezas que duermen sobre terreno, una vez que el taller entero deja de moverse. Un resto no se vuelve visual mientras otro use su colisión como apoyo de reposo. La política de esta escena toma como candidato visual un resto de hasta 0,028 m³ y 0,75 m de ancho o fondo, cerca del suelo (altura de la cara superior hasta 0,60 m al muestrear centro y esquinas). Un bloque de 0,18 m³ o más, dormido sobre terreno, se vuelve fijo. Son valores de juego ajustados para Nieves, no una ley universal ni equivalen a una garantía de paso en todas las rutas. El resto sigue siendo reactivable. Las promociones quedan registradas en [el guardado](NIEVES-RUINAS-GUARDADO.md); las partidas anteriores sin roles siguen cargando.

## Verificación

```powershell
pwsh -NoProfile -File tools/validation/nieves-physics/nieves-roles-restos.ps1
```

Corre el mismo derrumbe y la misma ruta con y sin roles en Vulkan nativo; verifica el punto de bloqueo y el destino, que la pieza fija no acepte empuje y que un durmiente sí despierte. Abre la partida guardada en otro proceso y compara la huella exacta del estado y los proxies. No usa FPS para decidir si el cambio es correcto: la atención está en la interacción y en cuántos colliders hacen falta.
