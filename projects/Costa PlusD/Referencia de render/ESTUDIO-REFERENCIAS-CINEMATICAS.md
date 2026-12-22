# Estudio de referencias: costa y noche urbana

Fecha de revisión: 2026-12-04. Objetivo: traducir dos referencias visuales a capacidades de render propias de PlusD; no reproducir shaders o recursos propietarios.

## Lectura de las imágenes

### Costa, polvo y agua

La imagen combina luz solar rasante, sombras de contacto, vegetación y terreno con variación de escala, polvo levantado por vehículos, agua con reflejos y estela, y exposición que conserva detalle en cielo y superficie. La sensación depende tanto de geometría/materiales y efectos de movimiento como del shader de agua.

### Ciudad nocturna y neón

La imagen combina superficies mojadas, muchos emisores pequeños y grandes, reflejos con varios niveles de rugosidad, rebotes de color entre edificios, niebla iluminada, contraste de exposición y altas luces controladas. La iluminación indirecta y el denoising temporal son parte central de esta apariencia; bloom solo no la produce.

Estas dos lecturas son inferencias visuales. La página pública de Rockstar muestra material oficial de Leonida, pero no especifica los pases internos de RAGE ni sus shaders: [Trailer oficial de GTA VI](https://www.rockstargames.com/videos/rkoctr1r).

## Qué documentan las fuentes técnicas

- CD PROJEKT RED describe Overdrive como un modo que incorpora renderizado *path traced*. NVIDIA explica que ese modo trata fuentes emisivas, sombras, reflejos e iluminación global con *full ray tracing*: [CD PROJEKT RED: requisitos y modo Overdrive](https://support.cdprojektred.com/en/cyberpunk%20/pc/sp-technical/issue/2383/path-tracing-overdrive-mode-requirements-how-to), [NVIDIA: Cyberpunk 2077 Overdrive](https://www.nvidia.com/en-us/geforce/campaigns/cyberpunk-2077/).
- Unreal documenta Lumen como GI y reflejos dinámicos. Los materiales emisivos pueden aportar luz indirecta; emisores pequeños y muy brillantes son difíciles y pueden generar ruido: [Lumen GI y reflejos](https://dev.epicgames.com/documentation/unreal-engine/lumen-global-illumination-and-reflections-in-unreal-engine).
- La niebla volumétrica de Unreal integra densidad y luz en vóxeles alineados a la cámara y usa reproyección temporal para suavizar el muestreo: [Volumetric Fog](https://dev.epicgames.com/documentation/en-us/unreal-engine/volumetric-fog-in-unreal-engine).
- Vulkan implementa ray tracing con estructuras de aceleración (BLAS/TLAS) y una ruta de ray query o pipeline RT; no es un shader fragment tradicional que se active con una opción: [Vulkan Guide: ray tracing](https://docs.vulkan.org/guide/latest/extensions/ray_tracing.html).
- La biblioteca NRD de NVIDIA es un denoiser espaciotemporal de señales RT; usa guías como normal, roughness, profundidad de vista y vector de movimiento: [NVIDIA Real-Time Denoisers](https://github.com/NVIDIA-RTX/NRD).

## Estado observado en PlusD

| Capacidad | Estado actual | Trabajo que queda |
| --- | --- | --- |
| PBR, mapas de base, normal, roughness/metal, AO y emisión | Contrato de material Vulkan presente | Afinar authoring/importación y validar cada canal con cartas de material. |
| Costa, cielo, niebla costera, sombras en cascada, agua, reflejos y probes | Integrados en el escenario Paseo | R04 añade cross chop y ensanchamiento ambiental de reflejos subpíxel; quedan estela/espuma, spray y polvo. |
| Bloom | Existe un halo de 16 muestras en composición | Cambiarlo por una pirámide multi-escala y medir halos/tiempo GPU en una escena con emisivos. |
| Iluminación global | Rebote/probes y aproximaciones de espacio de pantalla | No equivale a GI por ray tracing; falta una vía opcional de hardware RT y su fallback. |
| Niebla | Modelo costero analítico | Falta volumen local iluminado con historia temporal y rechazo de ghosting. |
| Antialiasing temporal | Hay reproyección para historia de superficies/reflejos | Falta un resolve temporal general con jitter, vectores y control de ghosting. |
| Transformación HDR de salida | Este corte añadió curva fílmica ajustada tipo ACES, con F9 como control existente | Medir exposición y saturación con carta HDR, cielo y emisores antes de fijar perfil. |
| Escenas de referencia | Paseo/Leonida cubren costa y exterior | Crear un banco urbano nocturno propio con asfalto mojado, neones y emisores; los shaders no sustituyen esos assets. |

## Cambio aplicado en este corte

`GPU/VULKAN/plusd-vulkan/shaders/post/curva-filmica.glsl` implementa la curva fílmica de altas luces; `scene/compose.frag` la llama después de componer bloom en luz lineal cuando está activo el modo de tonos (F9). Se conserva el modo lineal para comparación. Esto reduce el recorte duro de sol, reflejos y emisores; por sí solo no añade iluminación indirecta ni contenido a la escena.

R04 añade dos componentes de ola cruzada y envía la huella de onda subpíxel por `sceneMotion.z`. `compose.frag` atenúa SSR y reflejo planar nítidos a distancia y usa la radiancia ambiental suavizada de `water/costa.glsl`. El resto de efectos de estela, spray y polvo requiere sistemas de escena y partículas.

## Orden de trabajo recomendado

1. Añadir una escena de prueba nocturna propia con materiales PBR y emisores calibrados; conservar Paseo como escena exterior.
2. Calibrar la niebla de costa para conservar legibilidad del horizonte en día despejado y registrar perfiles por clima.
3. Añadir bloom multi-escala sobre HDR y definir intensidades físicas de emisores/locales, con perfiles y comparación A/B.
4. Construir la ruta de ray tracing opcional por módulos: consulta de capacidades, BLAS/TLAS, ray query/pipeline, señales de reflexión/GI y fallback por probes/SSR.
5. Añadir denoising espaciotemporal con G-buffer y motion vectors; medir ms, memoria y estabilidad de cámara/personajes.
6. Desarrollar niebla volumétrica local, spray/espuma de agua y polvo como sistemas temporales; probar movimiento y luz cambiante.
7. Completar un resolve temporal general y perfiles de calidad. Publicar p50/p95 de GPU para 720p, 1080p y 1440p.

El modo path tracing total es el escalón de coste más alto. El avance de PlusD debe poder activar cada sistema por perfil y conservar una ruta raster con probes/reflejos aproximados cuando la carga de RT no quepa en el presupuesto.

## Ejecutar Paseo desde cualquier directorio de PowerShell

El comando relativo `.\tools\plusd.ps1` falla si PowerShell está en `C:\Windows\System32`; además, la directiva de scripts de Windows puede bloquear `.ps1`. El lanzador `.cmd` ya cambia a la raíz del motor y no depende de la política de PowerShell:

```powershell
& 'C:\Users\Salazar\Documents\Game Engine PlusD\tools\launchers\costa\PaseoCosta.cmd'
```

Para una ejecución corta de diagnóstico desde cualquier directorio (el binario debe estar compilado):

```powershell
$env:PLUSD_VK_FRAMES = '24'
$env:PLUSD_VK_VALIDATION = '1'
& 'C:\Users\Salazar\Documents\Game Engine PlusD\target\debug\plusd-vulkan.exe' --costa 'C:\Users\Salazar\Documents\Game Engine PlusD\projects\Costa PlusD\Assets\Paseo.scene.json'
Remove-Item Env:\PLUSD_VK_FRAMES -ErrorAction SilentlyContinue
```
