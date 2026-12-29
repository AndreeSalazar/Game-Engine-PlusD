# Arquitectura de la pista Vulkan

## Implementación actual

La presentación usa un grafo de dependencias de orden fijo en [graph.rs](plusd-vulkan/src/present/graph.rs). [passes.rs](plusd-vulkan/src/present/passes.rs) graba el trabajo de escena. [record.rs](plusd-vulkan/src/present/record.rs) conserva las transiciones de la imagen adquirida. [timer.rs](plusd-vulkan/src/present/timer.rs) publica tiempos desglosados y agregados. Las responsabilidades de `frame` y `scene` de la tabla inferior se reparten entre módulos privados. Véase el [contrato y su alcance](../../docs/GRAFO-VULKAN.md) antes de abrir paquetes o introducir otra cola.

## Principio

Cada elemento de Vulkan se escribe **una vez**, en una categoría con dueño. Las
categorías de arriba consumen la API segura de las de abajo; ninguna vuelve a
crear instancia, dispositivo, memoria, sincronización o pipeline. Eso es lo que
evita repetir código: no hay dos formas de pedir un buffer ni dos formas de
esperar un fence.

wgpu queda como control de regresión hasta que Vulkan alcance paridad y después se
retira. Mientras tanto, la pista WGPU no recibe efectos nuevos: cada efecto se
implementa una sola vez, en Vulkan, o se documenta la diferencia.

## Categorías

| Categoría | Qué encapsula | Qué entrega | Qué NO hace |
| --- | --- | --- | --- |
| `core` | Cargador, versión, instancia, capas de validación, extensiones, mensajería de depuración y error tipado. | `Instance` seguro, lista de extensiones disponibles y faltantes. | Elegir dispositivo ni crear superficies. |
| `device` | Elección de dispositivo físico por capacidades, dispositivo lógico, familias de colas, features y límites. | `Device`, `Queues` (gráficos, presentación, transferencia, cómputo) y `Features`. | Asignar memoria ni grabar comandos. |
| `memory` | Tipos de memoria, subasignación por bloques, buffers, imágenes, staging y mapeo persistente. | `Allocator`, `Buffer`, `Image`, `Staging` con `Drop` y bytes lógicos. | Decidir layouts de imagen ni barreras. |
| `swapchain` | Superficie de Windows, formatos, modos de presentación, adquisición, presentación y recreación. | `Swapchain` con `acquire`/`present`, política de reciclado y resize. | Dibujar ni sincronizar pases. |
| `command` | Pools por familia, command buffers, envío único, fences, semáforos de línea de tiempo y barreras. | `Commands`, `Submit`, `Barrier`, `Timeline`. | Conocer materiales ni pases. |
| `shader` | Carga de SPIR-V, validación de entry points, reflexión de descriptores y push constants, caché por hash. | `ShaderModule` y `ShaderReflection`. | Crear pipelines. |
| `pipeline` | Layouts de descriptor, descriptor sets, push constants, pipeline gráfico y de cómputo. | `PipelineLayout`, `GraphicsPipeline`, `ComputePipeline`, `DescriptorSet`. | Elegir qué se dibuja. |
| `frame` | Attachments HDR y profundidad, *dynamic rendering* o render pass, frames en vuelo, timestamps y resize. | `Frame`, presupuesto de pases y reporte de ms. | Conocer la escena. |
| `scene` | Terreno, modelos, sombras en cascada, agua, post y HUD sobre la base anterior. | El renderer de PlusD. | Duplicar nada de las categorías previas. |

Regla de dependencia: `scene → frame → pipeline → shader → command → swapchain →
memory → device → core`. Nunca al revés. Una categoría no importa a otra que esté
por encima suyo.

El muestreo de la sombra (set 2) no vive en `shadow/`, que solo escribe el mapa:
lo compilan `scene/` y `water/`, así que su contrato está en `common/sun.h`. Es la
misma regla que gobierna el resto de `common/`: lo que compilan dos categorías no
pertenece a una sola.

## Shaders por categoría

Los shaders viven junto a la categoría que los compila, en subcarpetas por uso,
para que un pase nuevo no mezcle bindings con otro. El contrato de descriptores de
cada carpeta ya está escrito en `GPU/VULKAN/plusd-vulkan/shaders/`:

| Carpeta | Contenido |
| --- | --- |
| `common/` | Cámara, luces locales, recepción de sombras, viento y matemáticas compartidas. |
| `scene/` | Terreno, modelos con material PBR y cielo. |
| `shadow/` | Proyección de proyectores; escribe el mapa, no lo lee. |
| `water/` | Superficie de agua y reflejo planar. |
| `post/` | Exposición y tone mapping. |
| `ui/` | HUD y mira. |
| `compute/` | Visibilidad de terreno y argumentos indirectos. |

Cada carpeta documenta sus sets, bindings, formatos y estado de pipeline en un
`README.md` propio. Un shader no importa otro de una categoría distinta: lo
compartido va a `common/`.

## Dos formas de organizar los crates

La verificación previa actual (`tools/plusd.ps1`) **prohíbe que un paquete del
workspace dependa de otro**; solo el ejecutable raíz los conecta. Eso hace
imposible la cadena de arriba si cada categoría es un crate. Hay dos salidas y la
elección cambia dónde viven los archivos.

### Opción A · Un crate con módulos

```
GPU/VULKAN/plusd-vulkan/src/
  core/  device/  memory/  swapchain/  command/
  shader/  pipeline/  frame/  scene/
GPU/VULKAN/plusd-vulkan/shaders/
  common/  scene/  shadow/  water/  post/  ui/  compute/
```

- Respeta la regla actual sin tocarla.
- La reutilización se hace con módulos y `pub(crate)`, no con paquetes.
- Un solo `Cargo.toml`; el límite de 1000 líneas es por archivo, no por crate.
- Se puede extraer un crate después si una categoría se estabiliza.

### Opción B · Crates en capas

```
crates/plusd-vk-core/      cargador, instancia, validación, extensiones
crates/plusd-vk-device/    dispositivo, colas, features
crates/plusd-vk-memory/    allocator, buffers, imágenes, staging
crates/plusd-vk-frame/     swapchain, comandos, sincronización, attachments
crates/plusd-vk-graph/     shaders, pipelines, descriptores
crates/plusd-vk-render/    escena, sombras, agua, post, HUD
```

- Cada crate se puede usar por separado, que es lo que pediste.
- Exige cambiar `Assert-CrateBoundaries` para permitir dependencias dentro de
  `plusd-vk-*`, y registrar la excepción en `AGENTS.md`. Es el mismo tipo de
  excepción que ya se aceptó para `unsafe`.
- Seis `Cargo.toml`, seis ciclos de compilación y más ceremonia por corte.

### Recomendación

Empezar por **A** y extraer crates cuando una categoría tenga consumidor externo
demostrado (por ejemplo, si `plusd-vk-core` sirve a una herramienta fuera del
juego). B da independencia real, pero cambia una regla del proyecto y multiplica
la ceremonia antes de tener un solo píxel.

**Decidido: opción A.** El crate `GPU/VULKAN/plusd-vulkan` abrió con `core` y
`device`; B02 añadió `swapchain`, `command` y el consumidor `present`.

## Orden de construcción

| Corte | Categorías | Qué se ve | Prueba de salida |
| --- | --- | --- | --- |
| B02 | `core`, `device`, `swapchain`, `command` | Color sólido que responde a resize y minimizar. | Presentar en RTX 3060 con validación activa y ciclo abrir → resize → minimizar/restaurar → cerrar. |
| B03 | `memory`, `frame`, `scene` (terreno) | Terreno del valle con la cámara del juego. | Comparar con WGPU a la misma pose. |
| B04 | `shader`, `pipeline` | Material PBR y normales. | Carta PBR sin bandas de validación. |
| B05 | `shadow` | Cascadas con fundido entre rangos. | Recorrido de 100 m sin costuras. |
| B06 | `water`, `post`, `ui` | Agua, exposición y HUD. | Paridad visual con la pista WGPU. |
| B07 | `frame` (diagnóstico) | Memoria por tipo, barreras y ms por pase. | Método y números publicados. |

Cada corte abre solo las categorías que necesita. Abrir las nueve antes de B02
produce código sin consumidor, que es justo lo que la regla del proyecto evita.

## Contratos que se escriben una vez

- Un `Allocator` por dispositivo; nadie llama a `vkAllocateMemory` fuera de él.
- Un `Frame` describe los attachments; ningún pase crea los suyos.
- Un `Barrier` traduce layouts; ningún pase escribe `vkCmdPipelineBarrier` a mano.
- Un `ShaderModule` se cachea por hash del SPIR-V.
- Toda creación devuelve un tipo con `Drop`; no hay handles sueltos en la API pública.
- Los errores de validación son rojo, no advertencia.

## Decisiones que siguen abiertas

Las decisiones 1–6 (base, `unsafe`, ubicación, alcance del primer cuadro,
validación y puente de shaders) viven en [README.md](README.md). Estas continúan
la numeración:

| # | Decisión | Estado |
| --- | --- | --- |
| 7 | Lenguaje de shaders | B03a usa GLSL compilado con `glslc` y validado con `spirv-val` para Vulkan 1.3. |
| 8 | *Dynamic rendering* o render passes clásicos. | **Cerrada: dynamic rendering.** Sin `VkRenderPass` ni `VkFramebuffer`, el pase de color se abre y cierra con `vkCmdBeginRendering`. Coste: exige Vulkan 1.3 y la feature `dynamicRendering`, comprobadas al abrir el dispositivo. B02 presentó 90 cuadros con validación limpia. |
| 9 | Formato del color de escena: `R16G16B16A16_SFLOAT` o `B10G11R11_UFLOAT`. | Abierta hasta que exista un pase de escena (B03/B04). B02 presentó en `B8G8R8A8_SRGB`, que es el formato de swapchain, no el de trabajo. |
| 10 | Organización de crates: opción A o B. | **Cerrada: opción A.** Un crate `plusd-vulkan` con módulos por categoría. Se extrae un crate cuando una categoría tenga consumidor externo. |
