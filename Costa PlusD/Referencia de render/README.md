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
