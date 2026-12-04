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
& ./tools/verificar-referencia-render.ps1
& ./tools/plusd.ps1 -Offline -Run -Backend vulkan-native -Sector 'Costa PlusD/Assets/Paseo.scene.json'
```

El verificador comprueba el origen de la reflexión, los recuentos, la presencia de módulos y su conexión al punto de entrada GLSL. Los controles Vulkan compilan los shaders y ejecutan el Paseo. El inventario contiene 932 efectos y el mapa inicial vincula cinco. Cada vínculo representa una implementación aproximada.

## Integración por efecto

1. Para cada efecto, el HOST identifica las etapas, los recursos y los estados que declara la reflexión. Registrar el origen y cualquier dato inferido.
2. PlusD define el contrato del pase con formatos, unidades, entradas, salidas, orden y sincronización Vulkan. Implementar el pase en su módulo GLSL y enlazarlo desde Rust con ash.
3. Validar SPIR-V y el pipeline. Comparar dos capturas del mismo recorrido con la misma cámara y luz. Registrar estabilidad visual y tiempo GPU antes de extender el efecto a otros sectores.

El primer caso es el cabello. La reflexión identifica etapas con máscara, profundidad y clasificación por mosaicos. PlusD ya compone los bordes usando su propia marca de material y profundidad. Para el siguiente paso de cobertura, hay que definir cómo se acumulan varias hebras por píxel y cómo se conserva su contribución al mover la cámara. Las pruebas de Leonida separan traducción, creación de pipeline y ejecución. Una traducción válida aún depende de los recursos, descriptores y estados del entorno para el cual se produjo.
## Primer lote externo

Lote-sintetico.json contiene una orden clear_color con RGBA lineal. El ejemplo vulkan_demo acepta el lote mediante --lote-gpu. PlusD valida la versión y el rango RGBA antes de abrir la ventana. Luego adquiere la imagen, graba una limpieza con ash y la entrega a la ventana. El ejemplo repite la orden hasta cerrar la ventana o alcanzar PLUSD_VK_FRAMES.

La prueba en RTX 3060 presentó ocho cuadros. En la captura a 1280 × 720 todos los píxeles coincidieron con el verde solicitado. Un valor fuera de rango terminó con código 1. También pasó el recorrido habitual del Paseo durante 120 cuadros. El archivo de prueba tiene un productor sintético. La conexión de un productor Leonida en vivo todavía está pendiente.