# Atlas Boreal

Visor de terreno invernal procedural de **4.140 × 4.140 km**, alrededor de **17,14 millones de km²**. Las dimensiones describen un cuadrado original comparable en área a Rusia. La geografía se genera con una semilla. [Anuario demográfico de la ONU](https://unstats.un.org/unsd/demographic-social/products/dyb/documents/DYB2024/table03.pdf)

Desde la raíz de PlusD:

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend dx12 -Project 'projects/Test 3D World/Labs/Atlas Boreal'
```

- **WASD** mueve la cámara. **↑/↓** cambia la altura. Clic captura el ratón y **Esc** lo libera.
- **F1** recorre tres puntos de diagnóstico: origen, posición a aproximadamente 1 km y posición remota en X/Z [2.060 km, −2.060 km].
- La consola registra la página central, el origen local, cuántas páginas se generaron y cuántos bytes de geometría subieron desde RAM. También separa los tiempos de construcción, preparación de buffers y activación. El tiempo GPU requiere instrumentación por separado.

## Qué se prueba

| Sistema | Método |
| --- | --- |
| Escala | Límite de movimiento ±2.070 km en cada eje. La escena declara el origen inicial en metros. |
| Precisión | Posición global `f64`, direcciones de página `i64`, vértices y cámara `f32` cerca de un origen local. |
| Residencia | Cuadrícula de 13 × 13 páginas de 32 m. Si se cruza un límite cardinal se conservan 156 y se generan 13. |
| Relieve | Altura determinista y las mismas diagonales para la malla y la consulta de suelo de máxima resolución. LOD y frustum se seleccionan en coordenadas locales. |
| Horizonte | La niebla disimula el borde de la ventana cercana. Las montañas muy lejanas necesitan una representación de resolución más baja. |

El visor proyecta la velocidad horizontal 1,5 s y prepara como máximo una ventana en segundo plano. Conserva la actual hasta recibir el resultado. Al cruzar un borde con el mismo origen local, comparte el buffer de índices, copia en GPU los vértices que siguen vigentes y sube desde RAM solo los vértices nuevos. Cuando cambia el origen local o se salta con F1 a un sector lejano, prepara la ventana completa. La posición mundial permanece en `f64`.

Atlas genera relieve a partir de su semilla. El streaming desde disco queda para sectores con contenido autoral. El [tramo de Nieves](../Nieves/README.md) sirve de referencia para refugios, materiales y vegetación de primer plano.

## Evidencia

- Windows y RTX 3060. El origen presentó 1600 × 900 en DX12. La posición remota presentó a la misma resolución en Vulkan mediante una copia del manifiesto con el origen inicial cambiado.
- La compilación de desarrollo registró aproximadamente 0,99 s y 1,01 s de CPU para preparar y enviar las páginas iniciales, respectivamente. La prueba del workspace verifica que al cruzar un borde cardinal se generan 13 páginas, que los 156 bloques de vértices copiados coinciden con la construcción completa y que el terreno remoto coincide con la consulta de altura.
- En Windows con RTX 3060, 1600 × 900 y build de desarrollo, se cruzó un borde y se regresó en DX12 y Vulkan. Cada cruce subió 339.768 bytes de geometría desde RAM. Un salto frío con F1 preparó 169 páginas y 10.549.656 bytes en segundo plano. La activación en el hilo de ventana tomó 269–414 µs en los cruces cardinales. Los números excluyen el tiempo de ejecución GPU y de pantalla.
