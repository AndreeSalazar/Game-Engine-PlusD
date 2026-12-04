# WGPU

- [`plusd-render/`](plusd-render/) contiene el renderer compartido. `src/`
  tiene los pases, la presentación, las mallas, los materiales y los
  tiempos GPU. [`shaders/`](plusd-render/shaders/README.md) agrupa los WGSL por función.
- [`Kernel-GPU/`](Kernel-GPU/README.md) contiene el cómputo WGSL para
  visibilidad y selección LOD del terreno.

El selector `-Backend wgpu` ejecuta el juego con el backend Vulkan de WGPU.
La carpeta [D3D12](../D3D12/README.md) documenta la otra salida de este renderer.
