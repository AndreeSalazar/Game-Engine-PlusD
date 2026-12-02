# GPU · Pistas de backend

Esta carpeta separa las dos formas de hablar con la GPU para poder trabajar en
Vulkan sin arrastrar la abstracción de wgpu. Es contenido versionado: el plan, las
decisiones y la evidencia viven aquí; el código de cada pista vive en `crates/`,
porque la verificación previa rechaza dependencias entre paquetes declaradas fuera
del ejecutable raíz.

## Selección al arrancar

| Selector de `tools/plusd.ps1 -Run` | Qué ejecuta |
| --- | --- |
| `-Backend vulkan-native` | Valle recorrible con GLSL/SPIR-V. Requiere Vulkan SDK y admite `-Seed`. |
| `-Backend wgpu-vulkan -Project 'Family time test'` | Juego con wgpu sobre Vulkan. `vulkan` conserva el mismo significado. |
| `-Backend wgpu-dx12 -Project 'Family time test'` | Juego con wgpu sobre DX12. `dx12` conserva el mismo significado y sigue siendo el valor por defecto. |

Los dos árboles de shaders tienen sus propios archivos y contratos. [Vulkan nativo](../crates/plusd-vulkan/shaders/README.md) · [WGPU](../crates/plusd-render/shaders/README.md)

## Por qué existe

Hoy `plusd-render` es una sola implementación sobre `wgpu 30.0.1` con las features
`dx12`, `vulkan` y `wgsl`. `Backend` solo elige qué backend de wgpu se pide. Eso es
correcto para el port y para mantener una ruta raster funcionando, pero deja
decisiones de Vulkan fuera de nuestro control: barreras y layouts, render passes
frente a *dynamic rendering*, tipos de memoria, semáforos de línea de tiempo,
extensiones del adaptador y la política de presentación.

Separar las pistas permite responder esas preguntas con medidas propias sin poner
en riesgo la escena que ya presenta. El objetivo declarado es **enfocar Vulkan**;
DX12 sigue existiendo a través de wgpu como control de regresión.

## Contrato de aislamiento

| Pista | Posee | No posee |
| --- | --- | --- |
| `WGPU/` | Instancia, adaptador, dispositivo, cola, superficie, configuración, pases, materiales, shaders WGSL, presupuestos y diagnóstico actuales. | Decisiones de memoria, barreras o presentación propias de Vulkan. |
| `VULKAN/` | Instancia, dispositivos físicos y lógicos, colas, swapchain, sincronización, asignación de memoria, render passes y shaders SPIR-V. | La simulación, el contenido, la cámara o la composición de la escena. |

Lo que cruza el límite es **descripción de cuadro**, no código compartido:

- Cámara (ojo, base, proyección), tamaño físico y formato de destino.
- Terreno, modelos, instancias, materiales y texturas ya resueltos por `plusd-assets`.
- Luces, atmósfera, agua, HUD y mira.
- Resultado: formato presentado, contadores de draws y tiempos por pase.

Cada implementación usa sus propios módulos. El lanzador selecciona la pista. Dentro de `sandbox`, `--backend` selecciona la API de wgpu.

## Estado actual

| Pista | Estado | Evidencia |
| --- | --- | --- |
| WGPU | 🟢 En uso. DX12 y Vulkan presentan Nieves, Atlas, Embarcadero y el Patio. | `No incluye/CARRILES.md`, carriles R06a y R06c. |
| VULKAN | Valle indexado, cámara y profundidad. Win32 verificado. Xlib pendiente de ejecución en Linux. | [VULKAN](VULKAN/README.md) y carril B03b. |

Los dos renderizadores consumen mallas de `plusd-terrain` y vistas de `plusd-scene` a través del ejecutable. Cada renderer posee sus recursos y shaders. El [kernel WGSL](../crates/Kernel-GPU/README.md) selecciona visibilidad para WGPU. El [kernel Vulkan](../crates/plusd-vulkan/shaders/compute/README.md) tiene un contrato pendiente de implementar. Family Time completo se abre por WGPU.

## Decisión registrada

Base: **`ash`**, la misma versión que ya resuelve wgpu (`0.38.0`). Excepción de
`unsafe`: **un solo crate**, `crates/plusd-vulkan`, con
`[lints.rust] unsafe_code = "allow"` declarado en su `Cargo.toml` y justificado
ahí mismo. La API pública del crate es segura y cada bloque `unsafe` lleva su nota
`SAFETY`.

Coste aceptado: Cargo no permite combinar `[lints] workspace = true` con un
override, y un `forbid` del workspace no se anula con atributos. Por eso ese
paquete declara su tabla completa. Hoy el workspace solo fija `unsafe_code`; al
añadir otro lint hay que replicarlo en `crates/plusd-vulkan/Cargo.toml`.

## Orden de trabajo

| Corte | Estado | Entrega | Prueba de salida |
| --- | --- | --- | --- |
| B00 | 🟢 | Esta estructura, el contrato y el carril registrado. | Revisar enlaces y `git status`; el motor sigue compilando igual. |
| B01 | 🟢 | Decisión de base, excepción de `unsafe`, crate `plusd-vulkan`, instancia y dispositivo lógico, sonda `vulkan-probe` y contrato de shaders. | `tools/plusd.ps1 -Offline` verde y sonda con la RTX 3060 detectada, con y sin validación. |
| B02 | 🟢 | Swapchain Win32 con `oldSwapchain`, pool, semáforos por imagen y cuadro de color sólido en `vulkan_demo`. | Presentar en RTX 3060 con validación activa, resize, minimizar/restaurar y cierre sin fugas. |
| B03a | Vista nativa | GLSL, validación SPIR-V y pipeline de diagnóstico. | Dibujar con la capa de validación. |
| B03b | Windows verificado | Terreno indexado, profundidad y cámara. | 90 cuadros y ciclo de ventana con validación activa. |
| B04 | ⬜ | Diagnóstico propio: memoria por tipo, barreras y tiempos por pase. | Publicar método y números observados. |

## Reglas de la carpeta

- Una pista no importa la otra ni comparte módulos internos.
- Cada corte declara qué hace, qué come, qué entrega, por qué existe, archivos
  dueños y prueba de salida, como el resto de `No incluye/CARRILES.md`.
- La pista WGPU conserva la ruta raster jugable. Si una prueba de Vulkan falla, se
  registra el fallo y no se toca la pista WGPU para esconderlo.
- Los números se publican con método, escena, backend, resolución, GPU y muestras.
