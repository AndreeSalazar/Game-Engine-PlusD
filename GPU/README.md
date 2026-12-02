# GPU · Pistas de backend

Esta carpeta separa las dos formas de hablar con la GPU para poder trabajar en
Vulkan sin arrastrar la abstracción de wgpu. Es contenido versionado: el plan, las
decisiones y la evidencia viven aquí; el código de cada pista vive en `crates/`,
porque la verificación previa rechaza dependencias entre paquetes declaradas fuera
del ejecutable raíz.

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

Ninguna pista importa la otra. `sandbox` elige con `--backend`, y una pista que no
esté lista se declara en su README en lugar de fingir que funciona.

## Estado actual

| Pista | Estado | Evidencia |
| --- | --- | --- |
| WGPU | 🟢 En uso. DX12 y Vulkan presentan Nieves, Atlas, Embarcadero y el Patio. | `No incluye/CARRILES.md`, carriles R06a y R06c. |
| VULKAN | 🟢 Presenta por sí misma un color sólido desde el crate `plusd-vulkan`: swapchain Win32, comandos y sincronización, con resize y minimizar. | `VULKAN/README.md` y carril GPU B02. |

La pista Vulkan ya presenta un cuadro propio sin wgpu de por medio. Todavía no
dibuja geometría ni conoce la escena: el consumidor provisional es el ejemplo
`vulkan_demo`, que pasa por el bucle de `plusd-window`. La pista WGPU sigue siendo
la única que dibuja el juego, y esa es la condición para que la comparación de B03
tenga sentido. `sandbox --backend vulkan` se conectará cuando Vulkan pueda dibujar
la escena; adelantarlo hoy mostraría un color sólido en lugar del juego.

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
| B03 | ⬜ siguiente | Memoria de vértices e índices y el terreno del valle con la cámara del juego. | Comparar con la pista WGPU a la misma pose, resolución y exposición. |
| B04 | ⬜ | Diagnóstico propio: memoria por tipo, barreras y tiempos por pase. | Publicar método y números observados. |

## Reglas de la carpeta

- Una pista no importa la otra ni comparte módulos internos.
- Cada corte declara qué hace, qué come, qué entrega, por qué existe, archivos
  dueños y prueba de salida, como el resto de `No incluye/CARRILES.md`.
- La pista WGPU conserva la ruta raster jugable. Si una prueba de Vulkan falla, se
  registra el fallo y no se toca la pista WGPU para esconderlo.
- Los números se publican con método, escena, backend, resolución, GPU y muestras.
