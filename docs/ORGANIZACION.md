# Dónde va cada cambio en PlusD

Antes de crear una carpeta, identifica quién consume el cambio, qué datos recibe y quién conserva el recurso. Por ejemplo, Costa decide **qué** malla mostrar, el renderer decide **cómo** subirla y el proyecto guarda el archivo. Cada parte tiene un destino distinto.

## Mapa de decisiones

| Si el cambio afecta a… | Destino | Ejemplo o límite |
| --- | --- | --- |
| Arranque, entrada y composición del juego WGPU | `src/main.rs` y sus módulos | `project.rs` lee la configuración. `play.rs` conecta el juego con la aplicación. |
| Arranque y composición de la app ash | `src/bin/plusd-vulkan.rs`, `src/vulkan/` | `coast/` arma la escena. `gpu_batch/` traduce datos de HOST PORT. |
| Un sistema reutilizable con API propia | `crates/<nombre-del-paquete>/` | `plusd-game` recibe acciones y consultas de suelo. Sus pruebas se ejecutan sin GPU. |
| Recursos, comandos o presentación de un backend | `GPU/VULKAN/plusd-vulkan/` o `GPU/WGPU/plusd-render/` | El backend conserva buffers, imágenes y sincronización. Los tipos de la API gráfica quedan dentro de su implementación. |
| Prueba entre la app y un crate usando contenido de un proyecto | `tests/` en el ejecutable raíz | `pbr_chart_import.rs` prueba `plusd-assets` contra la carta PBR versionada sin copiar el GLB ni hacer que el crate dependa de `projects/`. El target requiere `wgpu-game`. |
| Cómputo WGSL de visibilidad | `GPU/WGPU/Kernel-GPU/` | El paquete se llama `plusd-kernel-gpu`. La aplicación entrega la fuente al renderer. |
| Ejemplo de interoperabilidad DX12 | `GPU/D3D12/host_port_dx12.rs` | Cargo lo registra como ejemplo del paquete raíz. |
| Un shader nuevo | `shaders/<función>/` del backend propietario | Elige el pase que lo compila. Usa `common/` cuando dos pases necesiten la misma fuente. |
| Una escena, modelos o ajustes de juego | `projects/<proyecto>/Assets/` y `ProjectSettings/` | Identifica cada proyecto por `ProjectSettings/Project.json`. Hay proyectos anidados, por ejemplo los laboratorios de Test 3D World. |
| Demostraciones integradas y marca | `assets/demo/`, `assets/branding/` | Verifica la procedencia y conserva las rutas de `include_bytes!`. |
| Python público, incluidos los auxiliares de contenido | [Construcción para blender](../Construcción%20para%20blender/README.md) | Agrupar por consumidor dentro de Python. Las fuentes, los renders y las recetas privadas permanecen fuera del repositorio. |
| Lanzadores, verificadores y conversores de otros lenguajes | `tools/` | Mantén `plusd.ps1`/`plusd.cmd` como entrada; las familias viven en `launchers/`, `profiling/`, `capture/`, `content/`, `fixtures/` y `validation/`. |
| Instrucciones reproducibles y evidencia | `docs/` para guías, `No incluye/` para evidencia local | La compilación debe funcionar sin la evidencia. Cargo genera `target/`. |

El [mapa de ejecutables](../src/README.md), las [reglas de GPU](../GPU/README.md) y las [licencias de contenido](ASSET-LICENSING.md) detallan cada frontera.

## De función a módulo o crate

1. **Mismo dueño y ciclo de vida.** Amplía el módulo actual. Usa nombres de archivo en `snake_case` que indiquen la tarea, por ejemplo `probe_bake.rs`.
2. **Responsabilidad separable.** Declara un hijo privado con `mod`. En un módulo `foo.rs`, añade `foo/bar.rs`. Si ya existe `foo/mod.rs`, conserva esa entrada. Rust admite ambas convenciones por separado. Limita la visibilidad a `pub(super)` o `pub(crate)` cuando haga falta compartir datos internos.
3. **Contrato independiente.** Antes de extraer un paquete, registra el consumidor real, entradas, salidas, necesidad de `std` y prueba aislada. Añádelo a `Cargo.toml`, hereda los lints del workspace y verifica `Cargo.lock`. Solo el paquete raíz conecta los paquetes del motor, salvo la dependencia fundacional documentada a continuación. Un nuevo backend debe declarar su ubicación en `Get-ExpectedPackageFolder` del lanzador.

**Ejemplo aplicado.** [present.rs](../GPU/VULKAN/plusd-vulkan/src/present.rs) controla el ciclo del cuadro. [present/upload.rs](../GPU/VULKAN/plusd-vulkan/src/present/upload.rs) implementa los métodos de carga de la misma estructura `Present`. [present/passes.rs](../GPU/VULKAN/plusd-vulkan/src/present/passes.rs) graba los pases. El módulo de carga conserva la feature `preview`, la API pública y el propietario de los recursos. El coste del traslado fue ajustar cuatro rutas relativas de mapas de material.

**Targets WGPU.** `raster.rs` compone los pases del valle. `raster/depth.rs` es dueño de `Depth32Float` para el tamaño actual y del binding de agua que lo consume. `raster/reflection.rs` es dueño del color/profundidad de reflexión a media resolución y de la transformación de cámara reflejada. `Raster` entrega tamaño, formato, agua y layouts; recibe un target privado que conserva los recursos juntos. Ningún tipo WGPU sale de `plusd-render`. Resize y restauración comprueban que ambos targets se regeneren con dimensiones actuales.

**Posprocesado temporal WGPU.** `post.rs` conserva la composición del pase, los targets HDR, el historial doble y el tono ACES. `post/temporal.rs` es dueño del jitter Halton y de la detección de cortes de cámara. `shaders/post/post.wgsl` hace la reproyección por cámara y profundidad, valida profundidad y limita el historial al vecindario actual antes de combinarlo. El pase consume la profundidad conservada por `raster/depth.rs`; `valley.wgsl` marca con alpha las superficies reactivas (animación, instancias que cambian, viento y marcadores), y el alpha de agua activa el mismo descarte. El historial solo se mezcla con `Rgba16Float`; con `Rgba8Unorm` continúa el tono ACES sin TAA. El renderer invalida el historial al cambiar tamaño, minimizar o detectar un corte.

## Contrato fundacional de física

La separación en 3fb1714 creó `plusd-physics` como dueño de `Bounds`, `Impulse` y consultas de contacto. `plusd-destruction` usa y reexporta estos tipos y consume las funciones de barrido/soporte. Son una base matemática compartida, no un acoplamiento entre render, ventana y juego.

La puerta estructural admite `plusd-destruction → plusd-physics`, siempre que el paquete destino sea una hoja sin dependencias. El ejecutable sigue componiendo el resto. Evita duplicar las matemáticas, no cambia el límite de 1000 líneas y no admite ciclos ni nuevas dependencias internas implícitas.

## Responsabilidades de presentación nativa

El dueño común es `GPU/VULKAN/plusd-vulkan/src/present.rs`. Su API pública se mantiene en `Present`. Dentro de `present/` se elige el módulo según el recurso que cambia.

| Pregunta | Ruta relativa | Comprobación |
|---|---|---|
| ¿Qué pases hacen falta y en qué orden se graban? | `graph.rs`, `passes.rs` | Dependencias válidas, pase opcional ausente y lectura del historial antes de sobrescribirlo. |
| ¿Qué se entrega a la pantalla? | `record.rs` | Transiciones de swapchain, lectura opcional y presentación. |
| ¿Cómo entra o sale una imagen de CPU? | `transfer.rs` | Formato, dimensiones, espera de valla y captura RGBA. |
| ¿Quién mide cada intervalo? | `timer.rs` | Correspondencia entre intervalos, vuelta del contador y sumas compatibles. |
| ¿Qué crea los recursos del escenario? | `upload.rs` | Preparación del terreno, materiales, imágenes y pipelines compatibles. |
| ¿Qué cambia después de cargar? | `upload/layers.rs`, `upload/environment.rs`, `upload/fracture.rs` | Residencia y visibilidad, clima y refugio, transformaciones y ráfagas de fractura, respectivamente. |
| ¿Cuándo se puede destruir una malla anterior? | `retire.rs` | Límites de la cola y valla de la última lectura. |

La lógica jugable sigue en `src/vulkan/coast/`. El coordinador de encuentros `outbreak.rs` conecta misión, gravedad, contactos y oleadas. Sus pruebas residen en `outbreak/tests.rs` y conservan el acceso a los detalles privados del módulo.

## Límite de tamaño y excepción local

El tope general es 1000 líneas físicas. El único margen autorizado es de diez líneas en `src/vulkan/coast/outbreak.rs` por la coordinación de contratos de gravedad, contacto y misión. Su objetivo es permitir el cableado de esos contratos sin fragmentar una transición de estado durante una integración. La nueva lógica de cada sistema pertenece a su submódulo. La excepción se aplica a la ruta exacta y se revisa al cambiar el dueño de la coordinación. Se mantuvo la separación de pruebas porque el archivo ya superaba incluso 1010. El [control de límites](../tools/validation/source-limits.ps1) se puede comprobar con `pwsh -NoProfile -File tools/validation/source-limits-test.ps1`.

## Revisión de un traslado

1. Anota origen, destino y consumidor. Busca usos con `git grep -n -F` y revisa `Cargo.toml`, `mod`, `#[path]`, `include_str!`, `include_bytes!`, `build.rs`, manifiestos de escena y lanzadores.
2. Comprueba el destino con `git status --short` y `git diff --check`. Compara SHA-256 para archivos movidos sin editar. Usa `git check-ignore -v` para la evidencia local. Los archivos necesarios para compilar deben quedar disponibles en un checkout limpio.
3. Ejecuta los controles desde la raíz con PowerShell. Con `-Offline` las dependencias deben estar en caché.

| Comando | Qué comprueba |
| --- | --- |
| `.\tools\plusd.ps1 -Offline -StructureOnly` | Límite físico por ruta, directorios de los paquetes que Cargo reconoce y dependencias entre miembros. Imprime el inventario ordenado sin compilar. |
| `.\tools\plusd.ps1 -Offline` | Controles anteriores, formato, Clippy de la app ash, pruebas de `plusd-vulkan` con `preview`, del binario y de física/destrucción/assets. |
| `.\tools\plusd.ps1 -Offline -Backend wgpu` | Controles previos, formato, Clippy de todos los targets y pruebas del workspace con sus features predeterminadas. |
| `cargo test --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan` | Prueba adicional de CPU que carga el Paseo de Costa y comprueba la caminata hasta el muelle. Detecta rutas rotas sin abrir una ventana. |
| `.\tools\plusd.ps1 -Offline -Run -Backend ash -Sector 'projects/Costa PlusD/Assets/Paseo.scene.json'` | Arranque real de Costa tras los controles ash. Para una prueba corta fija `$env:PLUSD_VK_FRAMES = '12'` en una sesión de prueba. |

El control rápido mide Rust, WGSL, GLSL (`.vert`, `.frag`, `.comp`, `.glsl`), PowerShell y MJS. Omite `.git/`, `target/`, `No incluye/` y directorios enlazados. La ubicación de módulos internos, los manifiestos fuera del workspace, las licencias y la imagen final requieren revisión aparte. Para cambios de ventana o GPU registra el hardware y comprueba abrir, redimensionar, minimizar, restaurar y cerrar.

## Prioridades tras la primera revisión

| Orden | Hallazgo | Siguiente cambio y prueba de salida |
| --- | --- | --- |
| 1 | El [manifiesto Vulkan](../GPU/VULKAN/plusd-vulkan/Cargo.toml) permite `unsafe_code` para ash. Esto difiere de la regla general de [AGENTS.md](../AGENTS.md). | Revisar en un carril propio el límite de las llamadas nativas y la herencia de lints. Comprobar ambos builds y la validación Vulkan antes de cambiar la política. |
| 2 | `src/project.rs` reúne deserialización, resolución de rutas y pruebas. | Al ampliar el formato, separar la lectura y validación de rutas en `project/paths.rs`. Probar rutas con espacios, absolutas y escapes de `Assets/`. |
| 3 | Los dos WGSL de cuadros externos viven en `shaders/external_frame/`. | Mantener los includes de HOST PORT en el renderer WGPU. |
| 4 | Profundidad y reflexión WGPU ya son módulos separados. | Mantener pruebas de resize, restauración y cámara reflejada. |

Estos pasos se abren cuando el consumidor necesite el cambio. No requieren crear carpetas vacías ni renombrar proyectos existentes.

## Categorías en la raíz

| Carpeta | Qué pertenece ahí |
| --- | --- |
| `src/` | Composición de los ejecutables, `atlas/` para el streaming, `benchmarks/` para medir y `vulkan/` para la aplicación ash. |
| `crates/` | Sistemas reutilizables y pruebas unitarias, sin depender de escenas concretas. |
| `GPU/` | Backends y sus shaders. El código de aplicación no es dueño de sus buffers. |
| `projects/` | [Escenas y juegos independientes](../projects/README.md), con sus assets y manifiestos. |
| `assets/` | Recursos pequeños compartidos de demostración y marca; no un directorio de importaciones temporales. |
| `tests/` | Pruebas de integración que conectan ejecutables, módulos o contenido versionado. |
| `Construcción para blender/` | Scripts de Python para personajes, entornos y utilidades externas. |
| `tools/` | [Lanzadores, perfiladores y conversores](../tools/README.md); validadores en `tools/validation/`. |
| `docs/` | Arquitectura y guías reproducibles. |
| `No incluye/` | Evidencia histórica y referencias locales que no hacen falta para compilar. |
| `target/` | Binarios y cachés regenerables, además de salidas iniciales de pruebas; no se versiona. |

**Limpieza segura:** los manifiestos, assets, notas y reportes únicos no son
archivos fantasma. Un duplicado de prueba se puede quitar de `target/` sólo
cuando la evidencia retenida tenga el mismo SHA-256. Para un archivo fuente
sin consumidor evidente, primero buscar referencias y ejecutar la prueba que
podría depender de él.

## Hoja fundacional CPU (30/12/2026)
plusd-vulkan consume plusd-cpu-kernels, hoja sin dependencias. API Rust segura; el unico puente de ensamblador vive en src/ffi.rs del nuevo crate, excepcion documentada solicitada por el autor. La puerta estructural admite esa arista de runtime y plusd-animation -> plusd-cpu-kernels exclusivamente como dev-dependency del inspector de malla; no admite esa dependencia en runtime ni otras; el resto conserva unsafe forbid. Ver docs/CPU-KERNEL-RULE.md.
