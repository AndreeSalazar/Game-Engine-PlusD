# Atlas Boreal

Visor de terreno invernal procedural de **4.140 × 4.140 km**, alrededor de **17,14 millones de km²**. Las dimensiones describen un cuadrado original comparable en área a Rusia. La geografía se genera con una semilla. [Anuario demográfico de la ONU](https://unstats.un.org/unsd/demographic-social/products/dyb/documents/DYB2024/table03.pdf)

Desde la raíz de PlusD:

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend dx12 -Project 'Test 3D World/Labs/Atlas Boreal'
```

- **WASD** mueve la cámara. **↑/↓** cambia la altura. Clic captura el ratón y **Esc** lo libera.
- **F1** recorre tres puntos de diagnóstico: origen, posición a aproximadamente 1 km y posición remota en X/Z [2.060 km, −2.060 km].
- La consola registra el origen, el número de páginas residentes, cuántas se generaron y el tiempo CPU de preparación y envío. El tiempo GPU requiere instrumentación por separado.

## Qué se prueba

| Sistema | Método |
| --- | --- |
| Escala | Límite de movimiento ±2.070 km en cada eje. La escena declara el origen inicial en metros. |
| Precisión | Posición global `f64`, direcciones de página `i64`, vértices y cámara `f32` cerca de un origen local. |
| Residencia | Cuadrícula de 13 × 13 páginas de 32 m. Si se cruza un límite cardinal se conservan 156 y se generan 13. |
| Relieve | Altura determinista y las mismas diagonales para la malla y la consulta de suelo de máxima resolución. LOD y frustum se seleccionan en coordenadas locales. |
| Horizonte | La niebla disimula el borde de la ventana cercana. Las montañas muy lejanas necesitan una representación de resolución más baja. |

La malla GPU se reconstruye y sube de forma síncrona cuando cambia la página central. Los saltos lejanos requieren generar un vecindario completo. La cola asíncrona, las subidas parciales, los presupuestos de cuadro y los sectores con contenido autoral son trabajo posterior. El [tramo de Nieves](../Nieves/README.md) sirve de referencia para refugios, materiales y vegetación de primer plano. Atlas Boreal sirve para medir la escala del terreno.

## Evidencia

- Windows y RTX 3060. El origen presentó 1600 × 900 en DX12. La posición remota presentó a la misma resolución en Vulkan mediante una copia del manifiesto con el origen inicial cambiado.
- La compilación de desarrollo registró aproximadamente 0,99 s y 1,01 s de CPU para preparar y enviar las páginas iniciales, respectivamente. La prueba del workspace verificó que al cruzar un borde cardinal se generan 13 páginas y que el terreno remoto coincide con la consulta en un vértice. Falta medir movimiento continuo en GPU y recorrer los destinos con F1.
