# Game PlusD

Motor gráfico propio en Rust para portar *Family Time* desde Unity. Las [reglas del proyecto](AGENTS.md) definen los carriles y su semáforo de verificación.

- `sandbox` conecta plataforma, escena, terreno, juego, assets, animación y renderizador.
- `plusd-window` gestiona la ventana nativa, el bucle de eventos y el DPI.
- `plusd-render` gestiona wgpu y la presentación. Su código usa `no_std` con `alloc`. Los backends de escritorio de wgpu usan `std`.
- `plusd-vulkan` abre la pista Vulkan nativa sobre `ash`. Hoy solo sondea cargador, extensiones y dispositivos; no dibuja. Es el único paquete con `unsafe` permitido.
- `plusd-scene` calcula la vista de cámara y `plusd-terrain` genera mallas reproducibles por semilla. Ambos son `no_std`.
- `plusd-visibility` prueba cajas contra el frustum en `no_std`. El ejecutable agrupa los rangos visibles de terreno para el renderer.
- `plusd-game` es `no_std` y mantiene el movimiento en suelo y las reglas de la entrega de comida.
- `plusd-assets` lee mallas rígidas, texturas embebidas, jerarquías y clips de GLB. `plusd-animation` evalúa la pose en `no_std` con `alloc`.
- `plusd-audio` decodifica WAV PCM16 y mezcla voces en `no_std` con `alloc`. La característica `device` envía las muestras al dispositivo de salida con CPAL.

## Ejecutar en Windows

Con Rust para `x86_64-pc-windows-msvc`, las herramientas C++ de Visual Studio y Windows SDK instalados, ejecutar desde la raíz.

```powershell
.\tools\plusd.ps1 -Run
.\tools\plusd.ps1 -Run -Backend vulkan -Seed 8942
```

La ventana abre el valle de 512 × 512 m con la semilla 8941, un tronco texturizado y un cachorro animado. Usa **WASD** para caminar. Haz **clic izquierdo** dentro de la ventana para mirar con el ratón. **Esc** libera el cursor y las **flechas** también permiten mirar. Acércate a la comida, apunta hasta que la mira se vuelva dorada y pulsa **E** para recogerla. Apunta al cachorro desde cerca y pulsa **E** para alimentarlo. **R** reinicia la prueba.

**F1** alterna entre primera persona y el visor orbital. Al entrar en el visor se libera el cursor. En el visor, las flechas orbitan, **W/S** ajustan el zoom y **R** reinicia la vista.

El registro indica chunks, triángulos, llamadas de dibujo y distribución por nivel de detalle al presentar la vista inicial o cambiar de modo o resolución. El terreno selecciona el LOD por error geométrico proyectado. Para comparar al mismo encuadre, ejecutar `.\tools\plusd.ps1 -Run -TerrainLodPixels 0`. Para enviar el terreno completo, añadir `-TerrainCulling off`. El descarte por cámara está activo por defecto.

El script comprueba el máximo de 1000 líneas por archivo de código propio y el formato antes de compilar. Después ejecuta Clippy y las pruebas del workspace. Añadir `-Offline` para trabajar con dependencias ya disponibles en la caché.

Cada crate puede construirse por separado. La verificación previa comprueba que el ejecutable sea quien conecte los paquetes. `TrialLayout` permite configurar la posición inicial, la comida y el cachorro al crear el juego.

## Pistas de GPU

El trabajo gráfico está separado en dos pistas aisladas que no se importan entre sí: [WGPU](GPU/WGPU/README.md) conserva la ruta raster que presenta todas las escenas y [VULKAN](GPU/VULKAN/README.md) es la pista nativa en curso. El [contrato de aislamiento](GPU/README.md) fija qué datos cruzan el límite y qué posee cada pista.

```powershell
cargo run -p plusd-vulkan --bin vulkan-probe
cargo run --example vulkan_demo
$env:PLUSD_VK_VALIDATION='1'; $env:PLUSD_VK_FRAMES='90'; cargo run --example vulkan_demo
```

La sonda informa la versión del cargador, las extensiones de instancia, si falta alguna extensión de superficie y los dispositivos físicos encontrados. No abre ventana ni dibuja. La demostración abre una ventana, crea la swapchain Win32 y presenta un color sólido que responde a redimensionar y minimizar; `PLUSD_VK_FRAMES` la cierra sola tras ese número de cuadros para la prueba automática.

## Abrir el proyecto Family time test

```powershell
.\tools\plusd.ps1 -Run -Project ".\Family time test"
```

El [proyecto de contenido](Family%20time%20test/README.md) reúne la escena editable, sus ajustes y los recursos locales. `sandbox` carga el proyecto y compone los crates. La mira también selecciona la cama. Al anochecer, el título de la ventana muestra si el cachorro recibió comida y cama. **R** vuelve a la mañana.

## Primer Juegos de Prueba Shooter

[Estación de Inercia y la base del motor](Primer%20Juegos%20de%20Prueba%20Shooter/README.md) reúne los crates, contratos, hitos y pruebas para un mundo de varios kilómetros con portales y una herramienta gravitatoria.

## Probar otro GLB

```powershell
.\tools\plusd.ps1 -Run -Model .\assets\demo\pup.glb
.\tools\plusd.ps1 -Run -Prop .\assets\demo\log.glb
```

El importador admite GLB con buffer interno, mallas triangulares opacas o con recorte alfa, materiales de una o dos caras, normales y nodos TRS con escala uniforme positiva. El color base combina el factor del material y, si existe, una textura PNG o JPEG embebida con `TEXCOORD_0`. El renderer usa sRGB y un nivel de textura. Un personaje puede traer un nodo de malla con un esqueleto y hasta cuatro influencias por vértice. `plusd-animation` deforma las posiciones y normales en CPU.

`-Prop` coloca la pose de reposo junto a la comida. `-Model` sustituye al cachorro y requiere los clips `Idle` y `Celebrate`. Sus canales admiten traslación y rotación con claves float en modo `LINEAR` o `STEP`.

```powershell
.\tools\plusd.ps1
```
