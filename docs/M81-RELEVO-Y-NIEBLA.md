# M81 · Cobertura móvil y niebla de calle en Vulkan

El encuentro de `src/vulkan/coast/outbreak` puede tomar una decisión cuando el jugador recoge un objeto. Una estación visitada antes de la recogida o el paso de una criatura cerca del objeto permite evitar refuerzos. La escena elige las ubicaciones, el texto y los sonidos. El motor decide el resultado una sola vez.

## Contrato de escena

El campo opcional `outbreak.relay` necesita `pickup`, dos oleadas y una criatura de `world_life.kaiju` (versión 3 o 4). El encuentro debe permitir desplazamiento por el mundo. `front` y `relay` comparten la misma capa y se excluyen al cargar.

| Dato | Validación y uso |
|---|---|
| `stations` | De uno a cuatro puntos [x, z] dentro del terreno. Cada punto debe distar del objeto más de cinco metros más el radio de la estación. |
| `station_radius` | De 0,5 a 4 m. El jugador debe entrar en ese radio para conseguir el enlace. |
| `cover_radius` | De 1 a 150 m. Se incluye el límite. Se mide en XZ entre el anclaje móvil de la criatura y el objeto. |
| `cues` | Seis textos en orden de búsqueda, enlace, cobertura, alerta, silencio y salida abierta. Cada texto debe ocupar de 1 a 96 bytes UTF-8, contener un carácter visible y carecer de controles. |
| `sounds` | Opcional. Tres WAV locales en orden de enlace, silencio y alarma, cada uno de hasta 256 000 bytes. Se validan incluso en las pruebas sin salida de audio. |

La distancia representa un encubrimiento de la señal. La regla es independiente del volumen y del dispositivo de audio. Antes de recoger el objeto, una barra violeta indica riesgo y dos barras cian indican protección. La cobertura de la criatura es temporal. El enlace de una estación dura hasta el reinicio. El primer contacto con el objeto fija el resultado. Si hubo alerta, la segunda oleada espera a que termine la primera y se cumpla la demora del encuentro. El arco cian indica que ya se puede salir. Al reiniciar se descartan la decisión y los indicadores anteriores.

## Coste y límites

En la escena de prueba, los sectores cargados bajo demanda ocupaban índices que antes se usaban para estructuras móviles. Ahora las capas 0 a 255 corresponden a sectores, 256 y 257 a vegetación, 258 a enemigos, 259 al frente o a las señales, 260 a resonancia y 261 a 263 al mundo móvil. El límite de carga síncrona sigue en 32 sectores. Las señales se envían a la GPU cuando cambia su estado.

El límite de obstáculos del encuentro pasa de 48 a 128, con hasta 512 esquinas. El grupo comparte los costes de navegación. Si todos los enemigos ven al jugador, se omite el cálculo de rutas. Los mapas con muchos obstáculos pueden encarecer tanto la creación del grafo como la búsqueda de caminos durante el combate.

Con `daylight.weather` en `ground_fog`, Vulkan activa el bit 31 y conserva los bits 27 a 29 para precipitación de pantalla. La niebla adicional se calcula por fragmento a partir de la distancia y de la altura a lo largo del rayo. Empieza a cuatro metros de la cámara y pierde densidad por encima de seis metros sobre el nivel del mar. La lluvia local con máscaras de techo pertenece a la escena.

## Verificación en Windows

La comprobación del motor se ejecuta con `tools/plusd.ps1 -Offline -StructureOnly` y `tools/plusd.ps1 -Offline -Backend ash`. Las pruebas de CPU cubren enlace, cobertura, alarma, reinicio, datos inválidos y separación de los bits del clima.

Para una prueba gráfica, pasar en `$project` un proyecto local que cumpla el contrato. Ejecutar en una consola de prueba.

```powershell
$env:PLUSD_STREAM_ASYNC = '1'
$env:PLUSD_VK_VALIDATION = '1'
$env:PLUSD_VK_ENTRADA_FIJA = '1'
$env:PLUSD_VK_FRAMES = '113'
./tools/plusd.ps1 -Offline -Run -Release -Backend ash -Project $project
```

Verificar la convivencia de las capas, la lectura de la silueta próxima y la ausencia de errores de validación. Para probar las decisiones, abrir el proyecto sin límite de fotogramas ni entrada fija y repetir la recogida con una estación visitada, durante el paso de la criatura y sin protección. El registro `relay: quiet` debe indicar verdadero, verdadero y falso, respectivamente. La tercera ejecución exige despejar los refuerzos antes de salir.
