# GPU · Pista WGPU

Pista en uso. Es la que presenta todas las escenas hoy y la que sirve de control
de regresión cuando la pista Vulkan avance.

## Qué posee

| Archivo | Líneas | Responsabilidad |
| --- | --- | --- |
| `crates/plusd-render/src/lib.rs` | 778 | Instancia, adaptador, dispositivo, cola, superficie, configuración, API pública y `Backend`. |
| `crates/plusd-render/src/raster.rs` | 778 | Uniform de cámara, selección de terreno, pases de sombra, reflejo, opaco y agua. |
| `crates/plusd-render/src/model.rs` | 489 | Mallas, instancias y buffers de modelos. |
| `crates/plusd-render/src/timing.rs` | 298 | Timestamps GPU por pase, muestreo cada 60 cuadros, p50/p95. |
| `crates/plusd-render/src/shadow.rs` | 294 | Textura `D2Array` de tres cascadas y pase de proyectores. |
| `crates/plusd-render/src/post.rs` | 229 | Tone mapping y presentación. |
| `crates/plusd-render/src/water.rs` | 228 | Superficie de agua y reflejo planar. |
| `crates/plusd-render/src/terrain_kernel.rs` | 212 | Envío y reutilización del kernel de visibilidad. |
| `crates/plusd-render/src/material.rs` | 195 | Mapas, muestreo y espacios de color. |
| `crates/plusd-render/src/local_light.rs` | 168 | Luces locales, huellas y bloqueadores. |
| `crates/plusd-render/src/hud.rs` | 141 | Marcos de HUD y atlas. |
| `crates/plusd-render/src/{reticle,mipmap,atmosphere}.rs` | 87 / 79 / 54 | Mira, mips y perfil de atmósfera. |
| [Shaders WGSL](../../crates/plusd-render/shaders/README.md) | 10 archivos | Módulos compartidos, escena, sombras, agua, post e interfaz. |
| `crates/Kernel-GPU/` | 1 WGSL + Rust | Kernel de visibilidad de terreno en GPU. |

`wgpu` se declara sin `default-features` y con `std`, `dx12`, `vulkan` y `wgsl`.
No hay backend OpenGL ni WebGPU en la ruta de escritorio.

Usa `tools/plusd.ps1 -Run -Backend wgpu-vulkan` o `-Backend wgpu-dx12` para arrancar. Los nombres `vulkan` y `dx12` también funcionan.

## Qué no debe filtrarse a la otra pista

- Suposiciones de DX12 (rangos de recurso, *enhanced barriers*, convención de
  clip space).
- Trucos de wgpu que Vulkan nativo no ofrece igual: `wgpu` deduce layouts y
  barreras, y eso no se puede copiar sin decidirlo explícitamente.
- Números de `timing.rs` como si fueran del pase aislado: miden el trabajo que
  wgpu agrupa, no los pases que Vulkan grabaría.

## Estado verificado

- `cargo test --workspace --locked --offline`: 56 pruebas, 0 fallos.
- `tools/plusd.ps1 -Offline`: formato y Clippy pasan; el único fallo es
  `project::tests::loads_a_project_with_spaces_and_keeps_asset_paths_inside_it`,
  que no puede crear un directorio en `%TEMP%` en hosts con esa ruta restringida.
  Con `TEMP` dentro de `target\testtmp` pasa.
- GPU: Nieves 1600 × 900 en DX12 y Vulkan, RTX 3060, con `GPU timings` por pase.

## Qué queda abierto en esta pista

- Cascadas de sombra sin fundido entre rangos y sin recorte de proyectores por
  cascada: a 4096 son 192 MB y tres veces el pase de sombra.
- `cascade_index` en `shadow_receive.wgsl` codifica el número de cascadas.
- Falta la comparación visual de la profundidad de recepción con tres cascadas.

Estos puntos se corrigen aquí, no en la pista Vulkan.
