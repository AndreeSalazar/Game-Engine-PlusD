# Nieves: activación de destrucción por proximidad

Desde la raíz, ejecuta `tools\launchers\nieves\NievesProximidad.cmd --fracture-seed 21`. Acércate al muro del taller, apúntale y pulsa **R**. **P** empuja restos alcanzables, **F10** muestra el estado en la consola y **B** reconstruye el muro explícitamente cuando estás cerca y no lo ocupas. Para un impacto débil, añade `--fracture-power 0.25`. El alcance del impacto apuntado en el modo proximidad es de **3 m** desde la cámara, además del rango de activación.

| Fase | Entra / sale (m desde el ancla del taller) | Trabajo |
| --- | --- | --- |
| Preparar | 24 / 28 | Un trabajador por taller prepara la estructura, las juntas y los cascos convexos. Mientras termina, incluso si el jugador llega de golpe, el muro permanece intacto con un único proxy de bloqueo. |
| Armar | 12 / 15 | Instala el resultado preparado; el caminante mantiene el proxy de muro completo. No hay fragmentos integrándose ni se aceptan golpes de rotura. |
| Activar | 6,5 / 8 | Permite consultas contra piezas y golpes válidos. Solo un impacto suficiente modifica juntas, astilla o desprende las piezas alcanzadas. |

La malla visible sigue en el sector activo aunque salgas del rango de colisión. No se cambia de modelo al cruzar las tres fases físicas. El bloqueador intacto no depende de mirar el muro. Durante la caída se conserva la simulación mientras el taller siga residente, aunque el jugador retroceda más allá de la zona de golpes. Los cuerpos que duermen mantienen sus proxies y no se integran mientras sigan estables. El polvo es un efecto sin colisión. El modo [Nieves Restos](NIEVES-ROLES-RESTOS.md) añade la conversión de fragmentos asentados a fijos o decoración sin colisión.

Al salir del rango de física deja de aportar colisiones y pasos de simulación, pero conserva el render. El render solo se retira al cambiar de sector. Los dos talleres conservan en RAM su estado, topología y poses; si se sale antes del reposo, el estado se pausa hasta volver. Al regresar se reconstruye la representación visual y se usan las colisiones de los restos, sin volver a provocar el impacto. Por defecto es memoria de sesión; `--fracture-save` habilita el [guardado en disco](NIEVES-RUINAS-GUARDADO.md). El número de talleres residentes en memoria no escala todavía a un mundo abierto.

## Dueños

- `plusd_destruction::activation`: política pura de distancias, preparación e histéresis, sin acceso al jugador ni al render.
- `plusd-destruction`: estructura, umbral por material, fractura y simulación de fragmentos; reutiliza las primitivas de colisión de `plusd-physics`.
- Nieves: distancias desde la posición del jugador, trabajo en segundo plano, proxy caminable, carga visual y conservación del taller por sesión.

## Verificación

```powershell
pwsh -NoProfile -File tools/validation/nieves-physics/nieves-proximidad.ps1
```

El recorrido nativo Vulkan con semilla 21 registra las bandas, verifica que un golpe fuerte no afecte al muro mientras se arma, comprueba que el muro bloquea al personaje, y confirma que un golpe débil no cambia las juntas cuando está activo. Después aplica el golpe normal, recorre los restos y cruza el radio de física para comprobar que la geometría siga en Vulkan a 40 m sin participar en colisiones. Compara exactamente piezas, orientaciones, colliders, juntas y reposo sin avanzar la simulación entre ambos snapshots. La recarga no debe generar otra vez ni la estructura ni el polvo.

Continúa en el [roadmap de física](FISICA-ROADMAP.md): categorías de restos según su rol de colisión.
