# Referencia de render de PlusD

Esta carpeta relaciona efectos de la reflexión local del paquete Xbox con implementaciones propias de PlusD. El catálogo registra el nombre del efecto, el recuento de técnicas y pases, el archivo GLSL y los datos que consume y entrega.

- [Correspondencias de PlusD](Correspondencias-render.json)
- [Catálogo de efectos](../Catalogo-render.html)
- [Índice de recursos por efecto](../Reflexion-render-indice.json)
- [Auditoría por pase](../Auditoria-tecnicas.json)
- [Evidencia GPU y pruebas visuales](../ESTADO_COSTA.md)

El HOST produce la reflexión y registra su SHA-256. PlusD conserva el índice, valida las correspondencias y ejecuta sus pases con Rust y ash. La reflexión permite estudiar registros de recursos y etapas. El orden del fotograma, las sincronizaciones, los formatos y la equivalencia visual se comprueban en el renderer propio.

## Verificación desde la raíz de PlusD

```powershell
& ./tools/validation/render/verificar-referencia-render.ps1
& ./tools/plusd.ps1 -Offline -Run -Backend vulkan-native -Sector 'Costa PlusD/Assets/Paseo.scene.json'
```

El verificador comprueba el origen de la reflexión, los recuentos, la presencia de módulos y su conexión al punto de entrada GLSL. Los controles Vulkan compilan los shaders y ejecutan el Paseo. El inventario contiene 932 efectos y el mapa inicial vincula cinco. Cada vínculo representa una implementación aproximada.

## Integración por efecto

1. Para cada efecto, el HOST identifica las etapas, los recursos y los estados que declara la reflexión. Registrar el origen y cualquier dato inferido.
2. PlusD define el contrato del pase con formatos, unidades, entradas, salidas, orden y sincronización Vulkan. Implementar el pase en su módulo GLSL y enlazarlo desde Rust con ash.
3. Validar SPIR-V y el pipeline. Comparar dos capturas del mismo recorrido con la misma cámara y luz. Registrar estabilidad visual y tiempo GPU antes de extender el efecto a otros sectores.

El primer caso es el cabello. La reflexión identifica etapas con máscara, profundidad y clasificación por mosaicos. PlusD ya compone los bordes usando su propia marca de material y profundidad. Para el siguiente paso de cobertura, hay que definir cómo se acumulan varias hebras por píxel y cómo se conserva su contribución al mover la cámara. Las pruebas de Leonida separan traducción, creación de pipeline y ejecución. Una traducción válida aún depende de los recursos, descriptores y estados del entorno para el cual se produjo.
## Primer lote externo

Lote-sintetico.json contiene una orden clear_color con RGBA lineal. El ejemplo plusd-vulkan acepta el lote mediante --lote-gpu. PlusD valida la versión y el rango RGBA antes de abrir la ventana. Luego adquiere la imagen, graba una limpieza con ash y la entrega a la ventana. El ejemplo repite la orden hasta cerrar la ventana o alcanzar PLUSD_VK_FRAMES.

La prueba en RTX 3060 presentó ocho cuadros. En la captura a 1280 × 720 todos los píxeles coincidieron con el verde solicitado. Un valor fuera de rango terminó con código 1. También pasó el recorrido habitual del Paseo durante 120 cuadros. El archivo de prueba tiene un productor sintético. La conexión de un productor Leonida en vivo todavía está pendiente.
### Esperar a un productor externo

La opción --esperar-lote-gpu recibe la ruta en la que un productor publicará el lote. PlusD espera hasta 120 segundos y abre la ventana al validar el JSON. Un productor puede publicar de una sola vez si escribe primero en un temporal del mismo directorio y luego lo renombra. La espera tolera la ausencia del archivo, una escritura incompleta y una infracción de uso compartido de Windows.

La prueba inició el receptor antes de publicar el JSON de una orden real capturada en Leonida. PlusD recibió ese lote y presentó ocho cuadros con la validación Vulkan activa. El modo recibe una orden de limpieza. Las listas de dibujo, texturas, descriptores y sincronización entre fotogramas todavía requieren un contrato de ejecución propio.
En la prueba conjunta se abrió primero el receptor y a continuación se inició Leonida con PLUSD_CLEAR_TRACE apuntando a un archivo nuevo. El juego emitió la limpieza RGBA [0,0,0,0] y PlusD presentó ocho cuadros a 720p en RTX 3060. Leonida mantuvo su destino original en Direct3D 12 y PlusD ejecutó la orden recibida sobre su propia ventana Vulkan. Queda por sustituir los lotes gráficos completos y presentar la intro.

La preparación independiente de la caché D3D12 de esta copia de Leonida registró 25.687 shaders en caché y 202 que el traductor no pudo convertir. El precalentamiento informó cero pipelines usados disponibles para preparar. Estas cifras no miden el rendimiento de PlusD ni la mejora de FPS de Leonida.
### Primer dibujo de un lote externo

Lote-triangulo.json solicita una limpieza y un dibujo con el pipeline propio preview_triangle, compilado a SPIR-V. El receptor admite la limpieza sola de la captura de Leonida y el lote de dos órdenes del triángulo. El pipeline se elige por un nombre admitido y la geometría del triángulo vive en el shader de diagnóstico de PlusD.

Pasó Clippy del ejemplo Vulkan y se presentaron ocho cuadros con validación en RTX 3060. La captura a 720p tiene las esquinas negras y el centro del triángulo coloreado. Este dibujo usa un productor sintético. Para reproducir un draw de Leonida se requieren geometría, texturas, descriptores y el pipeline correspondiente.
### Tamaño de ventana desde una presentación real

Con PLUSD_PRESENTACION_JSON, el visor de lotes lee los metadatos v1 del productor y usa el tamaño de la escena para pedir su ventana Vulkan. El productor de Leonida registró el primer Present con escena de 1920 × 1080 e interfaz separada de 3840 × 2160. La prueba abrió la swapchain de PlusD a 1920 × 1080 y presentó ocho cuadros en RTX 3060. El lote visual de la prueba contiene la limpieza capturada. El formato DXGI, el estado y el plano de interfaz se registran como metadatos para el futuro traspaso de recursos. Leonida todavía procesa su propia presentación.
### Presentación de una imagen externa

La opción --imagen-rgba recibe ancho, alto y un archivo de píxeles RGBA8 sRGB consecutivos sin cabecera. PlusD comprueba la longitud, crea una imagen Vulkan, sube sus datos una vez y usa un pipeline SPIR-V de pantalla completa para presentarla. La salida presenta color opaco. El cargador comparte la transferencia y las barreras con las texturas del Paseo.

Con validación Vulkan, los 921.600 píxeles RGB de la captura a 1280 × 720 coincidieron con el patrón externo de cuatro colores en RTX 3060. Pasaron los controles de PlusD y el Paseo presentó 120 cuadros. La prueba usa un archivo RGBA de diagnóstico. Quedan pendientes el recurso GPU compartido de Leonida, su señal de sincronización y la composición de la interfaz.
### Composición de escena e interfaz

La opción --imagen-rgba admite un segundo plano con su propio ancho, alto y archivo RGBA8 sRGB. PlusD usa el tamaño de la escena para la ventana y mezcla la interfaz con alfa recto en espacio lineal. La prueba en RTX 3060 compuso una escena de 640 × 360 y una interfaz de 1280 × 720. Los píxeles verificados fueron negro, rojo sRGB 188 al mezclar rojo al 50 % y verde opaco. Pasaron los controles del motor y el Paseo presentó 120 cuadros.

La sonda vulkan-probe confirmó que el driver de la RTX 3060 anuncia importación D3D12Resource para RGBA8 UNORM muestreable con asignación dedicada y D3D12Fence como semáforo de línea de tiempo. La prueba de composición carga archivos de diagnóstico. Falta exportar ambos recursos desde Leonida, importar sus handles en el mismo adaptador y completar la sincronización en ambas direcciones.
### Un fotograma de Leonida en la ventana de PlusD

El visor Vulkan acepta --imagen-png seguido de la ruta de escena y, opcionalmente, otra ruta para la interfaz. Leonida publicó el fotograma 512 de la ejecución de diagnóstico usando sus opciones de captura. PlusD abrió el PNG en una ventana propia de 960 × 540 y presentó ocho cuadros con validación Vulkan en la RTX 3060. La comparación confirmó que los 518.400 píxeles RGB de la captura coinciden con el PNG. Pasaron los controles de PlusD y el Paseo presentó 120 cuadros.

La prueba transfiere un solo fotograma guardado. La salida interactiva en una sola ventana requiere el canal de imágenes GPU y sincronización con el productor.
### Secuencia de fotogramas del productor externo

--flujo-png abre una ventana Vulkan y espera archivos frame-N.png en el directorio indicado. PlusD consume el más reciente que puede decodificar, omite capturas atrasadas y confirma el número tras presentar. Si la swapchain se recrea antes de confirmar el cuadro, se vuelve a intentar. El visor consulta el directorio cada 80 ms sin bloquear el ciclo de ventana.

La prueba arrancó el visor antes que Leonida y la ventana de PlusD llegó al fotograma 1024. Una segunda prueba publicó por orden tres capturas reales de esa ejecución. PlusD confirmó 1, 512 y 1024 y la capa Vulkan guardó tres salidas con SHA-256 distintos. Pasaron los controles de tools/plusd.ps1 y el Paseo presentó 120 cuadros. Este flujo usa capturas PNG para diagnóstico y no mide los FPS de la capa de compatibilidad. Leonida conserva el dibujo Direct3D 12 y su ventana durante la prueba.