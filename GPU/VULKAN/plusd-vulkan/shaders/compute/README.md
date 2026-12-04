# compute · visibilidad de terreno

Contrato para el kernel nativo. El visor B03b dibuja el terreno indexado
completo. La selección y el LOD en GPU se ejecutan hoy en
[Kernel-GPU para WGPU](../../../../WGPU/Kernel-GPU/README.md).

Selecciona páginas de terreno, calcula su LOD y escribe argumentos de dibujo
indirecto. No dibuja ni conoce materiales.

## Archivos

| Archivo | Etapas | Qué hace |
| --- | --- | --- |
| `terrain_visibility.comp` | compute | `workgroup_size(64)`; una invocación por página. |

## Sets

| Set | Binding | Recurso | Tipo Vulkan | Etapas |
| --- | --- | --- | --- | --- |
| 0 | 0 | `View` | `UNIFORM_BUFFER` (80 B) | compute |
| 0 | 1 | `pages` | `STORAGE_BUFFER` (`read_write`, 64 B por elemento) | compute |
| 0 | 2 | `draws` | `STORAGE_BUFFER` (`read_write`, 20 B por elemento) | compute |

`View` = cinco `vec4`: ojo/aspecto, derecha/culling, arriba/presupuesto,
adelante/altura y proyección. `pages` usa `std430`: `std140` desalinearía el
stride y la GPU leería basura.

`pages[i].lod2_history.z` guarda `nivel + 1`; `0` significa página sin muestra
visible todavía. Es el único estado persistente entre cuadros.

## Estado

- Descriptor sets con `STORAGE_BUFFER`; no hay sampler ni imagen.
- El dispatch es `ceil(pages / 64)`. El host valida rangos contra el índice antes
  de subir, igual que en la pista WGPU.
- Barrera `SHADER_WRITE → DRAW_INDIRECT` y visibilidad de `draws` al host: las
  escribe `command/`, no este shader.

## Reglas

- Un cómputo nuevo (oclusión, agua, niebla) es un archivo de esta carpeta con su
  propio set. No comparte el `View` de terreno salvo que use el mismo layout, y
  entonces se declara en `common/`.
