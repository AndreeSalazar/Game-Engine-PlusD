# La puerta del refugio corta la ventisca

Abre `NievesRefugioFab.cmd --forecast 17`, acércate a la entrada, mira la
puerta y pulsa **F**. También se puede operar desde dentro, cerca del marco.
La puerta y sus colisiones siguen siendo las originales.

- **Viento:** el ángulo real deja libre parte del vano. Al abrir, aumenta el
  viento interior y recupera agudos; al cerrar queda un fondo amortiguado.
  Cerca del umbral el cambio se mezcla de forma continua. El filtro afecta
  al bucle del viento, no a los pasos ni a los golpes del herraje.
- **Nieve:** una ráfaga baja se dibuja en el suelo frente al vano solo cuando
  hay viento suficiente y la hoja deja paso. Se recorta por la profundidad
  de la escena. La nieve baja exterior no atraviesa la envolvente del refugio.
- **Herraje:** suena al iniciar la apertura real y al alcanzar el cierre.
  La puerta que vuelve a abrirse al chocar con el jugador no dispara el
  pestillo. Los sonidos son generados por el motor; no se añaden grabaciones.

```powershell
.\tools\validation\nieves-world\nieves-refuge-door.ps1
```

La prueba usa la misma cámara y el tiempo de la tormenta fijo. Guarda la
puerta cerrada, abierta con corriente y abierta sin corriente. La última
comparación separa la ráfaga del cambio de geometría de la puerta. También
graba un WAV con la misma lógica de interacción, amplitud y filtro, manteniendo
quieto al oyente: cerrada → abierta → cerrada. El WAV usa viento fijo para
no confundir el efecto del vano con un cambio de clima.

No hay nueva simulación de humedad de botas o misiones del mapa en este cambio.
