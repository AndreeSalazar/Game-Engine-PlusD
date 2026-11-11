# Game PlusD

Motor gráfico propio en Rust para portar *Family Time* desde Unity. Las [reglas del proyecto](AGENTS.md) definen los carriles y su semáforo de verificación.

- `sandbox` conecta plataforma, escena, terreno, juego, assets, animación y renderizador.
- `plusd-window` gestiona la ventana nativa, el bucle de eventos y el DPI.
- `plusd-render` gestiona wgpu y la presentación. Su código usa `no_std` con `alloc`. Los backends de escritorio de wgpu usan `std`.
- `plusd-scene` calcula la vista de cámara y `plusd-terrain` genera mallas reproducibles por semilla. Ambos son `no_std`.
- `plusd-game` es `no_std` y mantiene el movimiento en suelo y las reglas de la entrega de comida.
- `plusd-assets` lee mallas rígidas, jerarquías y clips de GLB. `plusd-animation` evalúa la pose en `no_std` con `alloc`.

## Ejecutar en Windows

Con Rust para `x86_64-pc-windows-msvc`, las herramientas C++ de Visual Studio y Windows SDK instalados, ejecutar desde la raíz.

```powershell
.\tools\plusd.ps1 -Run
.\tools\plusd.ps1 -Run -Backend vulkan -Seed 8942
```

La ventana abre el valle de 512 × 512 m con la semilla 8941. Usa **WASD** para caminar y las **flechas** para mirar. Acércate al marcador naranja y pulsa **E** para recoger una ración. Acércate al cachorro y pulsa **E** para alimentarlo y ver su animación de celebración. **R** reinicia la prueba.

**F1** alterna entre primera persona y el visor orbital. En el visor, las flechas orbitan, **W/S** ajustan el zoom y **R** reinicia la vista.

El script comprueba el máximo de 1000 líneas por archivo de código propio y el formato antes de compilar. Después ejecuta Clippy y las pruebas del workspace. Añadir `-Offline` para trabajar con dependencias ya disponibles en la caché.

Cada crate puede construirse por separado. La verificación previa comprueba que el ejecutable sea quien conecte los paquetes. `TrialLayout` permite configurar la posición inicial, la comida y el cachorro al crear el juego.

## Probar otro GLB

```powershell
.\tools\plusd.ps1 -Run -Model .\assets\demo\pup.glb
```

Este visor espera un GLB con buffer interno, mallas triangulares opacas con normales y color de material, nodos TRS con escala uniforme positiva y clips llamados `Idle` y `Celebrate`. Los canales admiten traslación y rotación con claves float, en modo `LINEAR` o `STEP`. El próximo alcance del importador incluye texturas y skinning.

```powershell
.\tools\plusd.ps1
```
