# Game Engine PlusD

![Logotipo de PlusD](assets/branding/plusd-logo.svg)

**PlusD es un motor de juego y render en Rust para construir juegos propios.** Su objetivo gráfico prioritario es una ruta Vulkan nativa con ash, organizada en crates y preparada para crecer desde escenas pequeñas hasta una vertical slice de mundo abierto.

RAGE, Unreal Engine y otros juegos AAA sirven como inspiración visual y como referencia de técnicas documentadas públicamente. PlusD implementa sus propios sistemas. No depende de código interno de esos motores ni ejecuta el binario de un juego comercial bajo Vulkan.

## Objetivo

Construir un motor modular que reciba escenas, assets y lógica de juego mediante formatos y APIs propios de PlusD; prepare los recursos de CPU y GPU; y dibuje una experiencia jugable con iluminación, materiales, animación, agua, atmósfera y streaming escalables.

La meta inicial no es “tener todos los gráficos de un AAA”. Es completar una escena jugable pequeña —casa, costa, muelle, protagonista y NPC— con controles, interacción, iluminación de día y noche, materiales coherentes y mediciones reproducibles. Ese corte da una base reutilizable para los juegos que se creen después.

### Principios

- **Rust y crates con responsabilidades claras.** El juego compone sistemas; cada crate es dueño de una API pequeña.
- **Vulkan nativo como meta prioritaria.** GPU/VULKAN/plusd-vulkan usa ash; la ruta se promocionará a estable cuando pase los hitos de fiabilidad descritos en el roadmap.
- **Contenido desacoplado del renderer.** Escenas, materiales y assets se describen como datos; el backend los convierte en recursos y comandos GPU.
- **Calidad con presupuesto medido.** Cada mejora visual se compara con una cámara, escena, hardware y resolución fijos.
- **Inspiración, implementación propia.** Las referencias públicas guían categorías técnicas; shaders, código y contenido de PlusD se desarrollan o licencian para PlusD.

## Estado actual

Este inventario refleja el código y las bitácoras del repositorio al 5 de diciembre de 2026; no declara paridad con RAGE o Unreal.

- El workspace está en Rust 2024 y separa ventana, escena, terreno, juego, assets, animación, audio, vegetación, UI, visibilidad, sombras y render.
- Existe una ruta Vulkan nativa con ash y una escena de Costa/Paseo. Sus notas describen cielo y clima, sombras direccionales, iluminación PBR, oclusión aproximada, reflejos en pantalla, agua, mapeo tonal, luces locales y una primera composición de piel.
- Mandy se carga con esqueleto y animación. El cabello usa cintas derivadas de hebras y movimiento secundario aproximado; siguen pendientes la cobertura limpia de raíces, colisiones y simulación completa.
- Hay un Paseo local con vivienda, calle, muelle y vegetación, pero su cobertura de contenido, colisiones, NPC y recorrido en lancha está incompleta.
- En una prueba registrada en RTX 3060 a 1280×720, el Paseo presentó 120 cuadros. Una medición de un corte con cabello en cintas reportó medias GPU aproximadas de 8,30 ms en sombras, 4,40 ms en escena y 0,79 ms en composición. Es una observación de ese recorrido y esa configuración, no una cifra universal ni un benchmark AAA.
- Cargo sigue habilitando wgpu-game por defecto para el sandbox, pero tools/plusd.ps1 inicia ash por defecto. La ruta Vulkan nativa permanece marcada como preview hasta cerrar su hito de estabilidad. El ejemplo D3D12 no equivale a un renderer D3D12 nativo completo.

## Ejecutar la escena Vulkan de Costa

Desde PowerShell, en la raíz del repositorio:

    .\tools\plusd.ps1 -Offline -Run -Backend ash -Sector 'projects/Costa PlusD/Assets/Paseo.scene.json'

Controles documentados para el Paseo: WASD mueve al personaje; las flechas orbitan la cámara; F7 cambia clima; F8 cambia la hora; F9 alterna el mapeo tonal y F10 compara la composición.

-Offline requiere que las dependencias estén en la caché local. La ejecución Vulkan requiere un driver y SDK Vulkan compatibles.

Para registrar perfiles comparables de día y noche en Vulkan ash, consulta [docs/QUALITY-BASELINE.md](docs/QUALITY-BASELINE.md) y ejecuta `.\tools\plusd-profile.ps1`.

## Estructura

| Ruta | Responsabilidad |
| --- | --- |
| src/ | Sandbox WGPU, app nativa plusd-vulkan y módulos de la vertical slice. Ver [src/README.md](src/README.md). |
| crates/ | Ventana, escena, juego, assets, animación, audio, UI, terreno y sistemas comunes. |
| GPU/VULKAN/ | Renderer nativo Vulkan con ash, pases GLSL/SPIR-V y recursos de GPU. |
| GPU/WGPU/ | Renderer y kernel WGPU, backend alternativo y ruta de aplicación que hoy es predeterminada. |
| GPU/D3D12/ | Ejemplos y trabajo experimental de la ruta D3D12. |
| projects/ | Escenas y contenido organizado por proyecto. |
| assets/ | Assets de demostración y branding de PlusD. |
| tools/ y examples/ | Lanzadores, utilidades y visores de desarrollo. |
| docs/ | Roadmap, guías y criterios de calidad. |

El papel y el estado de cada backend están detallados en [GPU/README.md](GPU/README.md).

## Prioridades

1. Cerrar la línea base P0 de Costa con perfiles de día/noche, revisión visual y medición reproducible.
2. Consolidar la ruta Vulkan: ciclo de vida de ventana, swapchain, sincronización, recursos y validación.
3. Cerrar el contrato de materiales y la importación de assets con mips y streaming.
4. Resolver vectores de movimiento, antialiasing temporal y estabilidad de imagen.
5. Completar iluminación, reflejos y rebote indirecto con perfiles de calidad.
6. Mejorar personajes: piel, ojos, cabello, ropa, IK y transiciones de animación.
7. Escalar el mundo con LOD/HLOD, instancias y carga de sectores.
8. Terminar el corte jugable y sostenerlo con capturas y perfiles repetibles.

Cada prioridad tiene condiciones de cierre y dependencias en [docs/ROADMAP.md](docs/ROADMAP.md).

## Licencia

El código, la documentación y el SVG original del logotipo de PlusD se ofrecen bajo Apache License 2.0. El alcance no incluye automáticamente assets de terceros, datos extraídos de otros productos, marcas ni librerías externas; sus avisos y licencias siguen siendo los que les correspondan. Consulta [NOTICE](NOTICE) y [docs/ASSET-LICENSING.md](docs/ASSET-LICENSING.md).
