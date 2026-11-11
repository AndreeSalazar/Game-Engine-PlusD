# Game PlusD

Motor gráfico propio en Rust para portar *Family Time* desde Unity. Las [reglas del proyecto](AGENTS.md) definen los carriles y su semáforo de verificación.

- `sandbox` conecta plataforma, escena, terreno y renderizador.
- `plusd-window` gestiona la ventana nativa, el bucle de eventos y el DPI.
- `plusd-render` gestiona wgpu y la presentación. Su código usa `no_std` con `alloc`. Los backends de escritorio de wgpu usan `std`.
- `plusd-scene` calcula la vista de cámara y `plusd-terrain` genera mallas reproducibles por semilla. Ambos son `no_std`.

## Ejecutar en Windows

Con Rust para `x86_64-pc-windows-msvc`, las herramientas C++ de Visual Studio y Windows SDK instalados, ejecutar desde la raíz.

```powershell
.\tools\plusd.ps1 -Run
.\tools\plusd.ps1 -Run -Backend vulkan -Seed 8942
```

La ventana abre el valle de 512 × 512 m con la semilla 8941. Las **flechas** orbitan la cámara, **W/S** acercan o alejan y **R** reinicia la vista. El título muestra la semilla y los controles.

El script comprueba el máximo de 1000 líneas por archivo de código propio y el formato antes de compilar. Después ejecuta Clippy y las pruebas del workspace. Añadir `-Offline` para trabajar con dependencias ya disponibles en la caché.

```powershell
.\tools\plusd.ps1
```
