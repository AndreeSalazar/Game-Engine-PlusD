# PlusD VFX Maestro - leyes y puertas

Objetivo: efectos profesionales reutilizables en Vulkan sin convertir cada escena en una simulacion indiscriminada. Blender/Houdini inspiran autoria y perfiles; el juego conserva autoridad de eventos.

## Leyes de arquitectura
1. V01 **Separacion**: `plusd-vfx` es hoja Rust segura sin dependencias; no conoce ventana, Vulkan, nombres de armas, audio ni salud.
2. V02 **Contrato**: perfil versionado y limites; entradas invalidas se rechazan. Ningun archivo creativo es requisito del motor.
3. V03 **Tiempo**: simulacion fija independiente de FPS, con reloj del mundo y pausas; render no avanza estado.
4. V04 **Presupuesto**: limites por sistema y perfil Low/Balanced/High. Reducir densidad secundaria antes de silueta y respuesta importante.
5. V05 **Pool**: capacidad acotada, no crecimiento accidental, reciclar memoria. Expiracion y cancelacion limpias.
6. V06 **Causalidad**: emision desde datos del evento o contacto; semilla reproducible; no convertir VFX en reglas de combate.
7. V07 **Visibilidad**: estimar tamano proyectado y bounds; culling solo cosmetico, sin alterar simulacion del juego.
8. V08 **LOD**: conservar lectura de color, escala y ritmo; reducir estelas, gotas pequenas y detalles fuera de foco.
9. V09 **GPU residente**: malla base compartida, paquetes de instancia, buffers reutilizados y retiro con fence; sin reconstruir una malla completa para cada gota.
10. V10 **Stateless**: ondas, brillo y ciclos simples se evalúan analiticamente si no requieren memoria o colision.
11. V11 **Stateful**: usar integracion y colision solo cuando sean visibles/necesarias; separar emision secundaria de contacto.
12. V12 **Composicion**: volumen/humo a resolucion adaptable cuando resulte mediblemente mejor; profundidad y composicion coherentes.
13. V13 **Material**: relieve, emision y roughness en coordenadas del asset; filtrar detalles subpixel. No usar una textura o shader costoso para todo.
14. V14 **Sombra y RT**: no tratar cada particula decorativa como oclusor/Ray tracing; excepcion explicita y prueba visual. Caster real sigue conservador.
15. V15 **Memoria**: inventario por sistema, limite de VRAM y staging, sin picos por creacion repetida.
16. V16 **Examen**: A/B/A, mismo hardware, resolucion y entrada; medir p50/p95/p99, frame pacing, memoria y legibilidad. Nunca promover por media unica.

## Carriles y estado

| Carril | Dueño | Estado/puerta |
|---|---|---|
| Core, presupuesto, pool, contacto | crates/plusd-vfx | 0.1 local verificado: 5 pruebas Rust, consumidor M25. |
| Evento y perfil artístico | src/vulkan/coast/outbreak/resonance | M25 integrado; M23/M24; Low/Balanced/High con limites. |
| Buffer CPU reutilizable y bounds | src y GPU/VULKAN | reuso de buffers integrado y material 439 con desplazamiento cero certificado. |
| Instancias GPU, culling, compactacion | GPU/VULKAN/plusd-vulkan | pendiente, exige buffer residente y A/B; reutilizar draw_particles, WorldBurst y SmokeTrail existentes antes de crear otra ruta. |
| Sprite/estela/volumen | GPU/VULKAN | pendiente; aura actual por filamentos, no volumen nativo. |
| Examen largo y hardware inferior | tools/validation | pendiente, sin promesa de 60 sostenidos. |

## Referencias

- [Epic Niagara Scalability & Best Practices](https://dev.epicgames.com/documentation/unreal-engine/scalability-and-best-practices-for-niagara): limitar instancias, emisores y calidad.
- [Epic Lightweight Emitters](https://dev.epicgames.com/documentation/unreal-engine/niagara-lightweight-emitters-overview): eliminar ticks innecesarios para emisores analiticos.
- [Unity GPU Instancing](https://docs.unity3d.com/Manual/GPUInstancing.html): reutilizar geometria y variar datos de instancia.
- [NVIDIA GPU Gems, Off-screen Particles](https://developer.nvidia.com/gpugems/gpugems3/part-iv-image-effects/chapter-23-high-speed-screen-particles): representar efectos suaves a resolucion menor cuando el coste lo justifica.
- [SIGGRAPH 2007 GPU particle systems](https://advances.realtimerendering.com/s2007/index.html): estado de particulas y render GPU.

## Puerta local M25

186 pruebas app, 5 crate, 82 backend (1 ignorada), Clippy y estructura. Balanced instalado en el proyecto actualmente 720p: 111.10 FPS, p95 11.048 ms. 1080p alto sigue amarillo. Ver [VFX procedural 02](VFX-PROCEDURAL-02.md).