# Reglas de Game PlusD

## Objetivo

Portar *Family Time* de Unity a Game PlusD y usar ese proceso para dominar un motor gráfico propio. PlusD controla la escena, formatos y conversiones, visibilidad, materiales, WGSL, pases, presupuestos y diagnóstico. Rust es el lenguaje del runtime, winit gestiona la ventana y wgpu traduce el trabajo gráfico al backend. El driver y la API subyacente conservan sus responsabilidades.

## Carriles y semáforo obligatorio

1. Antes de trabajar, leer el carril activo en `No incluye/CARRILES.md` si está disponible. Cada tarea declara **qué hace**, **qué come**, **qué entrega**, **por qué existe**, **archivos dueños** y **prueba de salida**. En un checkout limpio, la descripción del cambio debe aportar esos datos.
2. Un carril tiene un alcance verificable. Cambios ajenos pasan a su carril. Una dependencia entre carriles se declara con el dato que cruza el límite y el hito que lo entrega.
3. **🔴 Rojo.** Hay un fallo comprobado o falta un insumo indispensable para ejecutar la prueba. Registrar el fallo, su evidencia y la acción de recuperación. Se corrige antes de avanzar en carriles que dependan de él.
4. **🟡 Amarillo.** Hay trabajo en curso o una prueba pendiente. Registrar cuál y cómo ejecutarla. El estado de compilación se registra por separado del estado de la prueba visual o de GPU.
5. **🟢 Verde.** Cumple el criterio del carril, pasan los comandos aplicables y existe evidencia de las pruebas manuales o automatizadas exigidas. Registrar comando, entorno y resultado. Una prueba omitida por alcance se identifica como tal.
6. Al cerrar un cambio de Rust ejecutar `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` y `cargo test --locked`. Los carriles de ventana y GPU exigen ejecutar el binario en el hardware objetivo. Un cambio de imagen o rendimiento incluye una comparación con escena, resolución, adaptador y backend registrados.

## Reglas de diseño

- Cada recurso tiene un dueño y un ciclo de vida. La ventana se crea desde `Resumed` y el render futuro responde a `RedrawRequested`. La plataforma controla ventana, DPI y eventos. El renderer controla superficie, targets y presentación.
- El tamaño físico cero suspende la presentación. Al cambiar la configuración de superficie, actualizar juntos los targets dependientes y sus bind groups. Cubrir la secuencia abrir → redimensionar → minimizar/restaurar → cerrar antes de ampliar el renderer.
- Mantener una ruta raster funcional durante el port. Path tracing es un carril explícito con escena de referencia, presupuesto y modo seleccionable. Las capacidades del adaptador y sus límites se comprueban al iniciar el modo. Fallos y cambios de modo se registran.
- Las decisiones técnicas explican el problema, la opción elegida, su coste y cómo se valida. Una dependencia nueva, una segunda implementación de un sistema o una abstracción común requieren un consumidor concreto. Los benchmarks publican su método y sus números observados.
- Conservar `Cargo.lock` y los archivos necesarios para ejecutar el código en un checkout limpio. Las rutas de contenido son configurables. Las instrucciones indispensables del build y las pruebas viven en archivos versionables.
- `No incluye/` contiene planes, bitácoras, capturas y evidencia local. Mantener inventario de archivos movidos, verificar su destino y su exclusión con `git check-ignore`. El motor se construye sin esa carpeta. Los assets de referencia permanecen fuera del runtime hasta convertir y validar una exportación. Los fixtures versionados registran procedencia.
