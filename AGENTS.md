# Reglas de Game PlusD

## Objetivo

Construir Game Engine PlusD en Rust para crear juegos propios, con Vulkan nativo mediante ash como ruta gráfica prioritaria. El motor organiza escena, assets, lógica, visibilidad, materiales, render, animación, audio y diagnóstico en crates con contratos claros. WGPU y Direct3D 12 permanecen como rutas separadas. El lanzador tools/plusd.ps1 prioriza ash; Cargo mantiene la feature wgpu-game por defecto para el sandbox existente hasta que la app Vulkan supere el hito de estabilidad. RAGE, Unreal y otros AAA son referencias de técnicas documentadas públicamente, no dependencias de código ni una promesa de ejecutar sus binarios o formatos privados. La meta de calidad se concreta en una vertical slice original, reproducible y perfilada.

## Carriles y semáforo obligatorio

1. Antes de trabajar, leer el carril activo en `No incluye/CARRILES.md` si está disponible. Cada tarea declara **qué hace**, **qué come**, **qué entrega**, **por qué existe**, **archivos dueños** y **prueba de salida**. En un checkout limpio, la descripción del cambio debe aportar esos datos.
2. Un carril tiene un alcance verificable. Cambios ajenos pasan a su carril. Una dependencia entre carriles se declara con el dato que cruza el límite y el hito que lo entrega.
3. **🔴 Rojo.** Hay un fallo comprobado o falta un insumo indispensable para ejecutar la prueba. Registrar el fallo, su evidencia y la acción de recuperación. Se corrige antes de avanzar en carriles que dependan de él.
4. **🟡 Amarillo.** Hay trabajo en curso o una prueba pendiente. Registrar cuál y cómo ejecutarla. El estado de compilación se registra por separado del estado de la prueba visual o de GPU.
5. **🟢 Verde.** Cumple el criterio del carril, pasan los comandos aplicables y existe evidencia de las pruebas manuales o automatizadas exigidas. Registrar comando, entorno y resultado. Una prueba omitida por alcance se identifica como tal.
6. Usar `tools/plusd.ps1` como entrada de verificación y `tools/plusd.ps1 -Run` para arrancar con los controles previos. El script rechaza archivos propios de Rust, WGSL, PowerShell y scripts MJS con más de 1000 líneas físicas antes de invocar Cargo. Luego comprueba formato, Clippy con advertencias como errores y pruebas de todo el workspace. Los carriles de ventana y GPU también exigen ejecutar el binario en el hardware objetivo.

## Organización de carpetas

- Antes de crear o mover código, consultar [docs/ORGANIZACION.md](docs/ORGANIZACION.md). Elegir el dueño según el consumidor y el recurso que cambia. Mantener la composición en `src/`, los sistemas comunes en `crates/<nombre-del-paquete>/`, las implementaciones gráficas en `GPU/<backend>/` y el contenido en `projects/`.
- Empezar con un módulo privado del dueño. Agrupar submódulos por responsabilidad y limitar la visibilidad a quien los usa. Documentar el consumidor y el contrato antes de abrir otro paquete.
- Tras un traslado, comprobar manifiestos, rutas de inclusión, configuración, scripts y pruebas. Usar `tools/plusd.ps1 -Offline -StructureOnly` para listar y verificar paquetes. Para cerrar el carril se mantienen los controles completos y las pruebas aplicables del semáforo.

## Reglas de diseño

- `sandbox` compone los crates y toma las decisiones de la aplicación. `plusd-window` encapsula winit, ciclo de vida, eventos, tamaño físico y DPI. `plusd-render` encapsula wgpu, superficie, recursos, pases y presentación. El main pasa el handle estándar y las dimensiones. Los dos crates se construyen por separado.
- `plusd-scene` entrega la vista de cámara en coordenadas de mundo. `plusd-terrain` consume una semilla y entrega una malla indexada con normales. El ejecutable traduce teclado a acciones y entrega los datos al renderer. Cada crate se abre cuando tiene un consumidor concreto en el juego o una herramienta.
- `plusd-game` consume acciones, tiempo y consultas de suelo. Entrega posición y estado de interacción. El renderer consume la representación del estado. El código de juego puede probarse sin ventana ni GPU.
- `plusd-assets` decodifica geometría, jerarquías y clips. `plusd-animation` evalúa los clips en CPU y entrega matrices de pose. `sandbox` conecta ambas APIs y selecciona el clip según el estado del juego. El renderer recibe las matrices y las mallas, y conserva sus propios buffers.
- Cada crate del workspace es dueño de sus módulos internos y expone una API pública pequeña. `sandbox` compone los crates mediante datos, configuración y callbacks. La verificación previa rechaza dependencias entre paquetes del workspace declaradas fuera de los ejecutables del paquete; tanto sandbox como plusd-vulkan componen crates mediante datos y configuración.
- Todo paquete Rust propio del workspace hereda `unsafe_code = "forbid"`. Validar tamaños, índices y formatos al cruzar los límites entre datos, GPU y plataforma. Las dependencias y los drivers requieren validación en ejecución y revisión propia.
- Usar `no_std` con `core` y, donde haga falta, `alloc` en los crates que lo permitan. Identificar las dependencias nativas que usan `std`. Los backends DX12/Vulkan y la ventana de escritorio se validan en un host con `std`.
- Cada recurso tiene un dueño y un ciclo de vida. La ventana se crea desde `Resumed` y el render responde a `RedrawRequested`. Ampliar la API de ventana conforme un consumidor necesite entrada, cursor, modo de pantalla o ventanas adicionales.
- El tamaño físico cero suspende la presentación. Al cambiar la configuración de superficie, actualizar juntos los targets dependientes y sus bind groups. Cubrir la secuencia abrir → redimensionar → minimizar/restaurar → cerrar antes de ampliar el renderer.
- Mantener una ruta raster funcional durante el port. Path tracing es un carril explícito con escena de referencia, presupuesto y modo seleccionable. Las capacidades del adaptador y sus límites se comprueban al iniciar el modo. Fallos y cambios de modo se registran.
- Las decisiones técnicas explican el problema, la opción elegida, su coste y cómo se valida. Una dependencia nueva, una segunda implementación de un sistema o una abstracción común requieren un consumidor concreto. Los benchmarks publican su método y sus números observados.
- Conservar `Cargo.lock` y los archivos necesarios para ejecutar el código en un checkout limpio. Las rutas de contenido son configurables. Las instrucciones indispensables del build y las pruebas viven en archivos versionables.
- `projects/Family time test/` es el proyecto de contenido. Guarda escenas, ajustes y assets del juego fuera de los crates. `sandbox` abre el proyecto con `--project`, traduce sus datos a las APIs del motor y aplica los overrides de arranque. El contenido recuperado de la build se guarda localmente bajo `Assets/Source/` y `Assets/Imported/`.
- Usar herramientas externas como Blender para crear contenido. Priorizar el juego ejecutable y su vista de prueba. Live Link es un carril posterior de herramientas y comparte los formatos y el renderer del juego.
- `No incluye/` contiene planes, bitácoras, capturas y evidencia local. Mantener inventario de archivos movidos, verificar su destino y su exclusión con `git check-ignore`. El motor se construye sin esa carpeta. Los assets de referencia permanecen fuera del runtime hasta convertir y validar una exportación. Los fixtures versionados registran procedencia.
