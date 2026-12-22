# Regla de Ojos

**La cámara no decide qué existe; decide qué se ve.** El primer corte
de Regla de Ojos es la capa de bloques fracturables de Nieves. Las
traslaciones y colisiones siguen en `plusd-destruction`. La GPU recibe
las cajas visuales y poses actuales; no necesita saber si el jugador
podrá atravesarlas, ni el solver necesita leer píxeles.

## Funcionamiento en Vulkan

1. La escena proporciona seis caras opacas por pieza. Un shader compute
   descarta las caras posteriores y las que quedan enteramente fuera del
   recorte de cámara.
2. Una cara se considera tapada sólo si **la misma caja opaca más cercana**
   tapa sus cuatro esquinas. Cerca del plano de recorte no se usa esa
   prueba. No se combinan varios tapadores ni se recicla la visibilidad de
   un cuadro anterior. Ante duda, se dibuja.
3. La GPU escribe los índices y el comando indirecto. El pase principal
   no vuelve a dibujar el lote completo y la CPU no lee la lista. Sombras
   y reflejos conservan el lote completo y sus propios puntos de vista.
   La oclusión del resto de la escena sigue con el depth test normal.
4. **F8** alterna la linterna de diagnóstico en el laboratorio. Está en el
   ojo y el material evalúa el cono, alcance y normal. La microtextura
   muestra mejor vetas y bordes bajo la luz; no aparecen triángulos ni
   colisiones nuevos. Por ahora ilumina las piezas del taller, no el
   terreno ni las construcciones importadas.

El descarte conservador funciona para **estas cajas opacas**. No se usa en
cristales, follaje, mallas abiertas, personajes ni toda la escena de Atlas.
No hay pirámide de profundidad global, LOD de geometría ni sombra de
linterna independiente: al compartir origen con el ojo, el depth test
mantiene las caras posteriores fuera de la imagen de esta prueba.

## Probar

```powershell
.\tools\launchers\nieves\NievesVulkanFractura.cmd
# Diagnóstico reproducible:
pwsh -NoProfile -File .\tools\validation\nieves-world\nieves-eyes.ps1
```

El script mide la pared desde el mismo encuadre con y sin descarte,
apuntando al taller y hacia otro lado. Compara la linterna apagada y
encendida y repite la misma fractura para comprobar que las colisiones
no cambian. Sólo su opción `--eyes-stats` lee contadores GPU y espera
una barrera; no se usa al caminar normalmente.

Para escalar, el siguiente corte es **oclusión de grupos de geometría
con profundidad**, antes de intentar convertir todo el Atlas al sistema.
Referencias internas: [Nieves](NIEVES-LAB.md) y
[destrucción procedural](NIEVES-FRACTURA.md).

## Resultado en Nieves, 2026-12-18

RTX 3060, 1600×900. De 282 caras del taller intacto, la GPU dibujó 86
en el pase principal, descartó 162 por orientación y 34 por oclusión.
Al mirar en la dirección opuesta dibujó **0**. El control de imagen
comparó 27 740 muestras de la pared: sin linterna, la diferencia de
color media con respecto a dibujar todas las caras fue **0** en esa
región. Con linterna, el mismo encuadre ilumina sin cambiar geometría.

El mismo recorrido de fractura produjo 3005 contactos y las mismas
posiciones de bloqueo y salida con o sin Regla de Ojos. P95 entre
presentaciones: 13,17 ms con descarte y 13,83 ms en el control, en una
corrida por modo con validación Vulkan y comprobación de sincronización.
No permite afirmar una ganancia estable del motor.
Evidencia local: `No incluye/Evidencia/Nieves-ash/2026-12-18/regla-de-ojos/`.
