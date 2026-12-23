# PlusD: puerta de salida de alfa

**Alcance:** beta del motor para desarrollar una aventura de acción 3D de un jugador en Windows, no paridad con Unreal ni RAGE. Las funciones experimentales pueden permanecer detrás de opciones. La beta exige que la ruta anunciada sea reproducible.

## Carril de estabilidad P1

| Qué hace | Qué consume | Qué entrega | Por qué | Dueños | Prueba de salida |
| --- | --- | --- | --- | --- | --- |
| Corrige composición, sombras y recuperación del visor | Diez imágenes, uniforme de escena, cámara de luz, tamaño físico | Bindings únicos, cascadas coherentes y reconstrucción tras OutOfDate | Evita layouts inválidos y reintentos sin reconstrucción | GPU/VULKAN/plusd-vulkan y src/vulkan/nieves/glb_view.rs | Pruebas CPU, Clippy, carta GLB pública en Vulkan con validación |

- Composición: imágenes 0–9, uniforme 10. La creación de paleta rechaza colisiones antes del driver.
- Sombras: radios 24, 64 y 128 m, enlazados en el orden de los samplers respectivos; se conserva la proyección ortográfica del shader de terreno que ya conoce el paquete de cámara y las deformaciones. El caster matricial sigue experimental; no se promete recorte alfa.
- Una invalidación exige recrear aunque el tamaño sea idéntico; cero píxeles suspende. Se prueba la decisión pura; falta provocar el error real durante el ciclo de ventana.
- Windows/RTX 3060/Vulkan 1.4.341: visor de carta PBR (11.140 triángulos, 12 partes y 8 texturas, 1280×720), cinco PNG, salida 0 con PLUSD_VK_VALIDATION=1 y sin mensajes reportados en el log. No es un benchmark ni prueba de todos los materiales o sombras.

## Criterios de aceptación de beta

| Carril | Evidencia existente | Cierre obligatorio |
| --- | --- | --- |
| P0/P1 — estabilidad Vulkan y estructura | Carta PBR, Costa y Nieves; controles separados | Cero errores de validación en recorrido con resizing, minimizar/restaurar, recarga y cierre; 30 minutos de juego continuo; puerta estructural, formato, Clippy y tests completos verdes. Dividir archivos >1000 líneas por responsabilidad sin eludir el guard. |
| P2 — contenido | Importación GLB y vista de color/albedo | Importar un modelo opaco, uno recortado, personaje animado y sus materiales desde un export de Blender; diagnóstico de errores, unidades, mips, límites; no modificar originales. |
| P3/P4 — render | HDR, PBR, sombras, agua, SSR/TAA experimentales | Comparar capturas y secuencias con cámara fija y móvil, día/noche, sombras cerca/lejos, transparencia y desoclusiones. Aislar efectos defectuosos en vez de activarlos por defecto. |
| P5 — personajes | Esqueleto, clips, cabello experimental | Locomoción, transiciones, deformación y animación facial según contenido; colisiones básicas y acciones con ritmo consistente. |
| P6 — recursos | Terreno paginado y selección de visibilidad | Carga/descarga de sectores pequeños sin bloqueo notable ni crecimiento sostenido de RAM/VRAM; instancias y LOD probados con métricas. No exige mundo masivo. |
| P7 — jugabilidad | Laboratorios jugables aislados | Una misión original completa de 10–15 min: entrada, movimiento, objetivo, combate, victoria/derrota, reintento, guardado y recuperación, audio/HUD y opciones. Pruebas externas sin instrucciones del autor. |
| P8 — rendimiento/distribución | Perfil GPU por pases y registros locales | Presupuesto elegido para RTX 3060 (objetivo 1080p/60 con p95 <=16,67 ms para la escena acordada, o modo 30 con <=33,3 ms); medir también p99, carga y VRAM/RAM en build release sin validación/captura. Verificar ZIP en Windows limpio en otro equipo sin SDK ni Blender, rutas relativas, licencias, entradas y logs de error. |

Los objetivos de rendimiento son criterios propuestos, no resultados ya alcanzados. El backend WGPU conserva sus pruebas separadas; DX12 nativo, ray tracing completo, multijugador y editor propio no son requisitos para esta beta.

## Avance del 22 de diciembre

La reorganización separó cocina/fractura, laboratorio, configuración CLI, estado de aplicación, arranque, entrada, simulación, presentación y pruebas. Todos los archivos bajo el límite; se conservó la extracción de pruebas físicas y el conversor GLB previamente preparados. Se rechazó omitir la regresión de guardado si no podía escribir; el PDB generado se apartó a target.

La única dependencia fundacional es la hoja de física documentada en ORGANIZACION.md. StructureOnly y la puerta ash pasan; 138 pruebas de Rust (13 backend, 80 aplicación, 39 destrucción, 2 física y 4 assets), sin omisiones. Las pruebas negativas de frontera se ejecutan con tools/validation/structure/crate-boundaries.ps1.

Nieves: captura de porche nocturno a 1600×900 con validación activa, dos cruces de sector, salida 0 sin mensajes de validación reportados. p95 entre cuadros de 19,99 ms en esa pasada de depuración con captura; no comparar con el presupuesto release. Captura independiente del ciclo de ventana; estabilidad temporal y sesión sostenida pendientes, no se declara beta.

La puerta ash volvió a pasar con 140 pruebas, y WGPU pasó 144 como compatibilidad.
El visor presentó tres tamaños reales, suspendió a 0×0, restauró y cerró con
validación Vulkan activa sin mensajes reportados. No activó el visor en
las comprobaciones; el driver no reportó OutOfDate espontáneamente.
Consultar [VISOR-GLB.md](VISOR-GLB.md) para reproducir.

Perfil Vulkan del visor: muestras individuales de CPU y GPU disponibles;
1200 cuadros sin límite y 1800 a 60 FPS, con 141 pruebas de la puerta ash.
La segunda sesión duró 33 segundos, con memoria privada estable en el tramo
medido (aproximadamente 259–260 MiB), no una garantía de ausencia de fugas.
Pendiente repetir en release, escena jugable y sesión prolongada.

P2 parcial: recorte MASK en visor GLB con cast de sombra opt-in y regresión
de píxeles (OPAQUE frente a dos factores MASK). La transparencia BLEND,
animación, recorte del atlas general de escena y calidad de sombras pendientes.
Véase [VISOR-GLB.md](VISOR-GLB.md).

## Próximo orden de ejecución

1. Cerrar P1: la puerta de estructura y las pruebas nativas ya pasan; el ciclo automatizado del visor (incluido rebuild inyectado de tamaño idéntico) pasa en RTX 3060; quedan la invalidación espontánea del driver, sesión sostenida y otras escenas. No relajar los controles.
2. Cerrar importación de una pieza articulada y material recortado; Blender es el taller, PlusD valida y presenta.
3. Perfil y regresión gráfica (P0/P3/P4): no aumentar efectos hasta tener temporal y sombras comparables.
4. Integrar una misión corta y empaquetar la beta de Windows. P6 se mide sólo a la escala de esa misión.

Para comandos y detalles de cada requisito, consultar [ROADMAP.md](ROADMAP.md), [QUALITY-BASELINE.md](QUALITY-BASELINE.md) y [ORGANIZACION.md](ORGANIZACION.md).

## Sombras direccionales Vulkan

Comparacion en el mismo encuadre de Nieves: porch, 21.7 h, pronostico 17,
tiempo meteorologico 86 s, 1600x900. En PowerShell, activar
$env:PLUSD_VK_VALIDATION=1 y $env:PLUSD_SHADOW_VISIBILITY=1 para una
captura de visibilidad (blanco iluminado, negro ocluido); retirar la
segunda variable para color normal. Usar una ruta de captura nueva.

    cargo run --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan -- --nieves 'projects/Test 3D World/Labs/Nieves' --practical-shot porch --solar-hour 21.7 --forecast 17 --weather-dynamic --weather-at 86 --mute --capture target/porche-sombras.png

Cascadas con radios 16/64/128 m y mapas 2048/2048/1024; el mismo
contrato Rust define dimension del mapa, proyeccion y span del receptor.
Alineacion al texel en el plano de luz, mezcla entre cascadas y sesgo
escalado por texel. Coste nominal de profundidad D32: 36 MiB frente a
12 MiB previos. Se retira jitter que alteraba la base ortonormal de
camara; el TAA con reproyeccion correcta sigue pendiente.

RTX 3060: 143 pruebas ash, comprobacion de formato, captura de
diagnostico y de color sin errores de validacion reportados; el recorte
GLB MASK conserva sus medidas verificadas (100%, 64.17%, 29.89%).
El contorno de sombras mejora; quedan bordes y franjas de luces
locales y materiales, estabilidad temporal, prueba dia/noche y perfil
release. Estas capturas no certifican calidad visual final.

### Aislar luz local y material

La variable opcional PLUSD_SHADOW_STAGE selecciona una vista nueva para
el mismo lanzamiento Nieves. Valores: directional (cascadas),
ambient (visibilidad AO), no-ambient (composicion sin multiplicar por
AO, conserva otras operaciones), local-direct (termino localDirect
explicito, comprimido para visualizar; no incluye emisivos/retorno
analitico ni todos los materiales), precompose (HDR de escena con
exposicion, sin composicion). El cielo y los sprites de nieve no son
comparables entre todos los modos de depuracion. Quitar la variable
para color normal.

En RTX 3060, el tramado de la madera ya aparece en local-direct y
precompose, y se conserva al desactivar AO. No procede bajar el sesgo
de sombra para eliminarlo. El material ahora usa un plano de
proyeccion no degenerado para caras horizontales, atenúa fibras y
poros por huella de pixel, filtra juntas por cobertura sin ensancharlas
artificialmente y no oscurece tres veces la misma junta. Las lineas de
la geometria del revestimiento y parte del entramado del alero
permanecen visibles; el cambio es moderado, no una solucion para
sombras locales verdaderas. Las luces de punto todavia recurren
a un proxy AABB y no a mapas por emisor, pendiente de un carril
con prueba de caster/receiver y coste.

143 pruebas ash, gate completo, dos cruces de sector por captura
y sin mensajes de validacion reportados. Capturas reales 1600x900:
ambient, local-direct, precompose, no-ambient, local-direct-after,
color-after. Los datos de prueba son diagnosticos, no benchmark.

### Sombra geometrica de un emisor local dirigido

El farol del porche tiene ahora un mapa de profundidad D32 de 1024x1024
(4 MiB nominales), seleccionado explicitamente por el adaptador Nieves
desde el indice de su luz. Se graba con la misma malla y shader de
deformacion que las cascadas, en perspectiva con semiangulo de 72 grados.
El receptor compara cada muestra PCF contra su interseccion con el plano
geometrico (no contra la micronormal del material). Fuera de la proyeccion
hay una transicion al proxy AABB existente; las otras luces lo conservan.

El mapa pertenece a Terrain y no se recrea con el tamano de ventana.
Se reserva el binding 8 para el mapa y se conserva el UBO 7 y los seis
atlas. Sin emisor seleccionado se liga una vista valida y no se muestrea
como sombra. La proyeccion comparte indice/direccion/escalas con el
caster; origin y radio se recuperan del registro de luces existente.
El contrato std140 queda exactamente en 16384 bytes: no se relaja su
limite portable; una ampliacion posterior debe dividir el UBO.

- PLUSD_SHADOW_STAGE=local-shadow: mapa de visibilidad del emisor
  seleccionado; puede incluir la aproximacion fuera de su proyeccion.
- PLUSD_NO_LOCAL_SPOT_SHADOW=1: volver al proxy para comparar.
- tools/validation/nieves-lighting/nieves_local_shadow_test.ps1: dos capturas reales
  de local-direct A/B, RTX3060, mismo encuadre 1600x900, hora/clima.
  Comprueba indicador del mapa, tamanos, validacion, region de la
  sombra proyectada por el tirador y region control en la puerta.
  PASS: disminucion media de 24.21 niveles de luminancia de pantalla
  (0..255) en la sombra, 0.0 en control; 80.7% de los pixeles de la
  region sombra caen mas de 15 niveles. No es una metrica general
  de calidad visual ni una estimacion de radiancia fisica.
- Puerta ash: 146 pruebas; regresion de GLB MASK conserva cobertura.
  Con mapa, p95 entre cuadros 23.23 ms en captura local-direct frente
  a 19.92 ms sin mapa en la misma sesion debug; color 25.08 ms.
  Falta perfil release, prueba de resize en Nieves con mapa activo,
  secuencias temporales y cubemap para luces omnidireccionales.
  No se promete calidad final: penumbra limitada, franjas residuales
  del modelo y luz de relleno/volumen de aire aun experimentales.

Regresion de compatibilidad ash: visor GLB sin mapa local paso el ciclo real de ventana (1280x720, 884x461, 1084x611, 0x0 y restore), rebuild inyectado, cierre y sin activacion observada.

### Barrido de sombra y coste release

PLUSD_SHADOW_SWEEP=1 con --practical-shot porch y --capture <png>
activa un barrido cinematografico de 60 cuadros a partir del replay
estable, no una simulacion de desplazamiento del personaje. La camara
oscila +/-0.6 m y retorna exactamente a su origen: 0/15/30/45/60.
Se escriben cuatro imagenes intermedias con sufijo -sweep-NNN.png
y la ultima en la ruta de captura solicitada. Archivos siempre nuevos.
El carril no altera la entrada normal, la fisica ni el encuadre sin
la variable de depuracion.

    .\tools\validation\nieves-lighting\nieves_shadow_sweep_test.ps1

Prueba visual automatizada con RTX3060, 1600x900, clima fijo 86 s:
local-shadow nocturno a 21.7 h, directional diurno a 12 h. Dos cruces
y 160 muestras del replay en cada modo. 30.284 muestras de pixeles
de fachada (cada cuarto pixel) identicas en los retornos 30 y 60,
para ambas sombras. Las posiciones desplazadas difieren claramente
(local 33.04 y 21.92 niveles medios RGB; direccional 33.48 y 24.86).
No demuestra ausencia de parpadeo en cada cuadro intermedio ni
estabilidad de color/TAA; la prueba aisla visibilidad. 147 pruebas
ash, formato, Clippy y estructura, sin diagnosticos Vulkan reportados.

Build release de d85f6d9, sin validacion, tres capturas independientes
en el mismo encuadre de porche 1600x900 y clima fijo, 100 muestras y
dos cruces: noche proxy gap p95 21.39 ms, noche mapa 25.85 ms, dia
mapa 24.64 ms. No es benchmark sostenido ni prueba de 60 FPS; incluye
ritmo de presentacion y otras cargas del PC. Siguiente: instrumentar
GPU por pase en Nieves para atribuir el coste antes de optimizar;
mantener compare A/B y no interferir con Blender.

### Perfil de GPU separado por pase de sombras

Cinco timestamps por cuadro, separados en preparacion+cascadas,
mapa local, escena (incluye planar si existe) y composicion/historial.
La API original de tres tiempos del visor conserva sombras como suma
de los dos primeros; ambos getters consumen la misma muestra anterior.
Nieves registra 100 muestras de replay estable si PLUSD_GPU_TIMINGS=1;
los percentiles del total se calculan por suma de cada cuadro, no
sumando percentiles de distintos cuadros.

RTX 3060, release, 1600x900 noche 21.7 h, clima fijo 86 s,
sin validacion, tres capturas independientes A/B/A:

| Configuracion | GPU total p95 | Setup+cascadas p95 | Local p95 | Escena p95 | Composicion p95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Proxy | 20.84 ms | 11.47 ms | 0.00 ms | 7.73 ms | 2.61 ms |
| Mapa | 24.09 ms | 11.35 ms | 4.17 ms | 7.85 ms | 2.03 ms |
| Proxy repetido | 20.29 ms | 11.27 ms | 0.00 ms | 7.18 ms | 2.02 ms |

100 muestras GPU por pasada. Los timestamps incluyen sus limites
de pase y sincronizacion; no son cronometros de shaders aislados.
No se cumple todavia el presupuesto p95 de 16.67 ms. El coste mayor
esta en la preparacion/cascadas y el nuevo mapa local; priorizar
recorte conservador de indices de terreno en sombras antes de subir
resolucion o agregar mas luces. 148 pruebas ash y puerta completa.

Compatibilidad: visor GLB release con validacion y cap60, 120 muestras, API agregada previa sigue funcionando (GPU p95 3.57 ms, gap p95 17.45 ms), sin diagnosticos reportados.

### Recorte conservador de casters de terreno

La malla de terreno rigido 15/16 construye AABB por rangos contiguos
de hasta 6144 indices al cargar. En los pases de profundidad se
comprueba la interseccion conservadora con el volumen ortografico
o perspectiva de luz, se juntan rangos consecutivos y se conservan
orden, vertices e indices. Los materiales sin contrato rigido y
las mallas con ventanas de indices siguen sin recorte. No cambia
el pase de color. PLUSD_SHADOW_UNCULLED=1 restaura el dibujo completo.

    .\tools\validation\nieves-lighting\nieves_shadow_culling_test.ps1

RTX3060, 1600x900, sombra local de noche y direccional de dia:
52.334 muestras de fachada y primer plano identicas por modo entre
el dibujo completo y recortado. El cielo/arboles animados fuera
de esas regiones no se declaran identicos. 151 pruebas ash;
sin mensajes de validacion reportados. Release, 100 muestras GPU:

| Casters terreno | Total GPU p95 | Setup+cascadas p95 | Mapa local p95 |
| --- | ---: | ---: | ---: |
| Completos | 24.33 ms | 11.37 ms | 4.19 ms |
| Recortados | 23.75 ms | 11.29 ms | 3.69 ms |
| Recortados, repeticion | 23.95 ms | 11.34 ms | 3.79 ms |

Mejora pequena (0.38-0.58 ms del total observado), no cierre del
objetivo. Limite: falta reducir los casters de las decoraciones
con contratos de deformacion conservadores; los objetos dinamicos
sin limite verificable deben mantenerse.

### Recorte de casters de decoraciones con deformacion acotada

La misma unidad de 6144 indices admite ahora lotes cuyos materiales
tienen contrato explicito de posicion en terrain.vert. Los materiales
de decoracion rigidos no requieren margen extra; 10/12/13 tienen
margen 0.22 m en X (amplitud maxima 0.21), y 17 conserva +/-1.2 m en
XZ (flex <=0.5; amplitud de viento <=2.33 con storm y gust acotados).
Cualquier lote que contenga una puerta, personaje, fractura, nieve
dinamica, cielo, u otro material sin limite conocido, no se descarta.
No se modifica el pase de color ni la deformacion real.

RTX3060, A/B debug con validacion, igual encuadre y clima:
52.334 muestras de fachada/primer plano exactamente iguales en
cada modo de sombra. Release color, A/B/A con 100 muestras GPU:

| Lotes de casters | Total GPU p95 | Setup+cascadas p95 | Mapa local p95 | Gap p95 |
| --- | ---: | ---: | ---: | ---: |
| Completos | 25.21 ms | 11.67 ms | 4.55 ms | 25.69 ms |
| Recortados | 20.32 ms | 9.87 ms | 1.05 ms | 20.75 ms |
| Recortados, repeticion | 20.19 ms | 9.70 ms | 1.05 ms | 20.47 ms |

Reduccion observada de ~19-20% del tiempo GPU total y ~77% del
mapa local, sin alterar las muestras de sombra verificadas.
No se promete 60 FPS sostenidos: quedan 3.5 ms o mas para el
objetivo p95 GPU de 16.67 ms. La captura release de fachada
fue identica en la primera comparacion, y la repeticion difiere
en menos de 0.001 nivel medio por canal. 151 pruebas ash.
Medir tambien escenas moviles y resize en Nieves; futuro nuevo
material/deformacion debe mantener fallback o documentar su limite.

### Variante experimental de vertex shader de profundidad

PLUSD_SHADOW_DEPTH_VERTEX=1 selecciona el mismo terrain.vert sin
salidas de color/normal/movimiento, con glslc -O y spirv-val; la
ruta MASK no cambia. SPIR-V 55.188 bytes vs 77.568 de la variante
completa. La regresion
tools/validation/nieves-lighting/nieves_shadow_culling_test.ps1 -DepthVertex confirma
52.334 muestras iguales de fachada y primer plano por modo
en RTX3060, sin diagnosticos Vulkan. Build release, 100 muestras
GPU p95 con recorte de casters activo en ambas variantes:

| Shader | GPU total | Setup+cascadas | Local |
| --- | ---: | ---: | ---: |
| Completo | 19.89 ms | 9.47 ms | 1.33 ms |
| Profundidad | 20.64 ms | 9.80 ms | 0.90 ms |
| Profundidad repetida | 20.54 ms | 9.62 ms | 0.87 ms |

El mapa local mejora aislado, pero el total no mejora. No sustituir
la ruta por defecto ni presentar la reduccion de bytes como rendimiento.
Queda opt-in experimental para comparar adaptadores. Se corrige tambien
el seguimiento de dependencias de local-spot.glsl en build.rs.
151 pruebas ash, capturas reales y validacion.

### Recorte conservador de geometria fuera de la camara

Los mismos lotes acotados de casters se reutilizan en la proyeccion
perspectiva de la escena principal y del reflejo planar (su propia
camara). Los lotes desconocidos o con ventanas de indices conservan
dibujo completo; no se alteran indices, materiales, orden ni poses.
PLUSD_SCENE_UNCULLED=1 desactiva solamente este recorte de camara;
PLUSD_SHADOW_UNCULLED=1 desactiva solamente el de luz.

    .\tools\validation\nieves-lighting\nieves_shadow_culling_test.ps1 -SceneCull

RTX3060 en debug/validacion, porche 1600x900 dia/noche: 52.334
muestras RGB de fachada y primer plano; de dia cero diferencias,
de noche 15 muestras difieren con media absoluta RGB 0.00023/255.
Se admite una variacion pequena por nieve/temporal, no cambios de
geometria. 151 pruebas ash, y pruebas GLB MASK/ciclo de ventana pasan.

Release A/B/A, recorte de sombras activo en ambos, clima fijo,
100 muestras GPU durante replay de porche noche:

| Rangos de escena | GPU total p95 | Escena p95 | Gap p95 |
| --- | ---: | ---: | ---: |
| Completos | 20.22 ms | 8.45 ms | 20.43 ms |
| Recortados | 18.39 ms | 6.80 ms | 18.72 ms |
| Recortados, repeticion | 18.49 ms | 6.92 ms | 18.97 ms |

Reduccion total observada 1.73-1.82 ms, escena 1.53-1.65 ms.
Todavia no se certifican los 60 FPS (objetivo 16.67 ms), menos aun
1080p o estabilidad de 30 minutos. No aumentar resolucion ni carga
de mapas sin medir primero los siguientes pasos.

### Granularidad de visibilidad: 128 triangulos por lote

La variable PLUSD_VISIBILITY_BATCH_TRIANGLES acepta 64, 128, 256,
512, 1024, 2048 o 4096; mantiene triangulos enteros, limites y orden.
Se elige 128 por defecto en base al experimento RTX3060 de Nieves,
sin afirmar que sea optimo para todos los adaptadores/escenas.

Mismo build release, 1600x900 porche noche, 100 muestras GPU por
pasada, dos cruces, clima congelado, ambos recortes activos;
sin validacion durante el perfil:

| Triangulos/lote | GPU total p95 ms | Gap p95 ms |
| ---: | ---: | ---: |
| 4096 | 18.86 | 19.25 |
| 2048 | 18.44 / 18.32 | 18.78 / 18.56 |
| 1024 | 17.91 | 18.17 |
| 512 | 17.49 | 17.78 |
| 256 | 16.73 / 16.92 | 17.04 / 17.37 |
| 128 | 16.23 / 16.81 | 16.74 / 17.29 |
| 64 | 16.67 | 17.22 |

El centro de fachada release (1070x450) resulta identico para
las primeras capturas 128/2048; repeticion de 128 difiere menos
de 0.001 nivel RGB medio. Con nuevo default, la regresion de
52334 muestras por modo de sombra, GLB MASK y resize/minimizar/
restaurar del visor pasan con Vulkan validation. 152 pruebas
ash, fmt, Clippy, build y estructura.

Cercano al objetivo GPU de 16.67 ms a 1600x900 en este caso
(una pasada lo cumple, la repeticion queda ligeramente por encima);
no certifica 60 FPS sostenidos ni 1080p. No prolongar tuning de
una escena en perjuicio de contenido. Siguiente: estabilidad
prolongada cuando el PC este libre, prueba de resize Nieves
con mapa activo, GLB rig y animacion con fixture reproducible.

### Personajes: primer fixture rigged y oraculo CPU

GLB versionado original tests/fixtures/rigged-two-joint.glb, dos
placas articuladas, dos joints y clip Bend de 1 s. Se genera con
tools/fixtures/make_glb_skin_fixture.py, sin Blender ni assets de
terceros. El importador plusd-assets y Animator+Skin de Rust se
ejecutan de verdad: la raiz permanece fija, la punta rota 90 grados
a 0.5 s y retorna exactamente a los vertices iniciales a 1 s.
Esta prueba es referencia CPU para contrastar skinning GPU, no un
resultado de personaje animado en el visor. Proximo: empaquetar la
paleta de GPU y verificar siluetas renderizadas por Vulkan.

### Personajes: skinning GPU en visor GLB (fixture)

El visor ash conecta el importador y Animator existentes a la paleta de
actor en Vulkan: malla bind inmutable, matrices 3x4 y pesos UNORM16;
el vertex shader hace la deformación, no se reenvían vértices por cuadro.
RTX 3060 / Vulkan 1.4.341: GLB de dos joints Bend 1s, 31 poses; 1426 muestras
de raíz fijas, centro del extremo -139.97/+132.82 px y PNG inicial/retorno
idénticos. Capturas reales con validation; regresión GLB MASK estático,
resize/minimizar/restaurar y puerta ash de 155 pruebas. Limitado a un clip
LINEAR T/R, un skin, materiales opacos; pendiente piel de pesos mezclados,
texturas reales, selección de clips, locomoción y prueba visual prolongada.
No equivale a un personaje comercial ni declara beta.

### Reflejos opacos: diagnóstico material y preview SSR

Encontramos SSR anterior de roughness/metalness constantes, sobrescrito por
resolveEdges. Se reemplaza por una prueba opt-in con datos de atlas PBR real
(5 bits roughness + 5 metalness en alfa de sceneLight, solo vistas 18–20).
El rayo reutiliza intersección perspectiva finita del agua, sin modificar
su camino. Se aplica contribución después de composición de luz, con
confianza y Fresnel aproximado; la ruta normal no activa SSR opaco.
RTX 3060, Vulkan 1.4.341, 1280x720: fixture original de dos receptores,
646 muestras en metal con acierto (+135.85 niveles R promedio), 592 de
metal sin acierto y 589 de material mate idénticas a la base. Validación
sin mensajes. No declara reflejos fuera de pantalla, energía, rugosidad
difusa, movimiento ni coste final; siguientes pruebas por carril.

**Madurez visual, por prioridad (no cantidad de efectos):**

| Sistema | Estado en ash | Cierre requerido |
| --- | --- | --- |
| PBR/HDR y sombras | Implementados, pruebas de materiales/cascadas y un foco local | Entornos distintos, exposición, alpha, estabilidad y presupuesto. |
| SSR | Agua/planar existentes; metal opaco preview por material | Desoclusiones, normal map, rugosidad, fallback de probe, energía y coste. |
| SSS | Difusión de pantalla piel ID 4, 16 taps, radios 4/12 mm | Mapa de espesor, perfiles de piel, contraluz, ojos, importación de personaje. |
| SSAO y rebote | Aproximaciones de pantalla y probes | AO sin franjas, iluminación fuera de pantalla, escenas de referencia. |
| TAA/reconstrucción | Historial parcial, no TAA estable general | Vectores de movimiento, jitter coherente, disoclusiones y secuencias. |
| Personajes y contenido | GLB rig único, MASK estático | Pesos mixtos, múltiples clips, texturas, piel, cabello, locomoción y LOD. |
| Ray tracing/indirecta avanzada | Opcional, no requisito de beta | Hacerlo solo tras perfil y fallback raster; no inferir soporte RT por Vulkan. |

La prueba de ciclo de ventana del 22 dic. tras recompilar SSR falló la primera
vez por timeout de cierre: log solo registra el tamaño inicial y rebuild
inyectado. Repetición con el mismo binario pasó tres tamaños, suspensión,
restauración y cierre sin mensajes de validation. No atribuir causa sin
instrumentar arranque; próximo P1 espera explícita del primer cuadro y
rebuild antes del resize. MASK, rig y las 155 pruebas pasaron.

P1: el harness de ventana ahora espera los eventos de presentación y no
un sleep fijo. Prueba real con demora de 2500 ms del primer cuadro sin
bloquear el event loop: esperó 2515 ms, resize/minimizar/restaurar/cierre PASS,
y repetición normal PASS sin activación observada. Se conserva el timeout
original de cierre y el fallo anterior en evidencia local. Todavía pendiente
resize con mapa local de Nieves activo y sesión prolongada.
### Personajes: pesos compartidos y selección de animación

Fixture GLB original conectado y texturizado (6 vértices, 4 triángulos,
2 joints con pesos 100/0, 50/50 y 0/100), dos clips LINEAR T/R; selección
explícita `--clip` por nombre único. Prueba CPU de paquete GPU frente a
posiciones analíticas, rechazo sin selección/clip inválido/ambiguo;
RTX 3060 validation: Bend and shift y Lift, 31 poses cada uno, albedo
tricolor con silueta deformada, PNG retorno idéntico por clip. 156 pruebas
ash; falta material de piel real, transición, animación facial, locomoción,
pruebas de sombras y escena jugable. No se modifica el archivo de Blender.

### Personajes: sombra de rig y MASK dinámico

El visor tiene `--capturas-sombra-rig`, receptor ampliado y captura de
visibilidad direccional más iluminación a 0/mitad/retorno. El rig MASK
activa el caster de recorte existente, compartiendo skinning y UV con color.
RTX 3060, validation: 1703 muestras de sombra cambiadas en receptor;
963 vuelven a luz +54.74 luminancia y 255 se oscurecen -53.94, control
sin cambios. Variante alfa recorta 781/447 muestras de sombra en dos poses
sin sombras extra en las regiones medidas; conserva 52.8/50.1% de muestras
coloreadas. Retorno PNG exacto (color/visibilidad, ambas variantes).
156 pruebas ash, no se reclama soporte general de transparencias ni
sombras de luces locales en personajes.

## P1 — Ciclo de ventana con sombra local activa (Nieves)

    .\tools\validation\window\vulkan_glb_window_cycle.ps1 -UseExistingBuild -Nieves

Ruta dedicada `--nieves <proyecto> --ciclo-ventana <directorio-nuevo>`:
porche 21.7 h, pronóstico 17, weather-at 86, silencio. Recorre el replay
existente de dos cruces, vuelve al refugio y espera sus muestras; luego
captura el framebuffer y deja de solicitar cuadros continuamente hasta
una acción de ventana. Cada presentación de prueba exige que el target
de foco local geométrico siga activo; un resize no descarga su recurso.
Se inyecta rebuild del mismo tamaño una vez, después resize, minimizar,
restaurar y cerrar. Se usa el tamaño físico real de ventana al recuperar
OutOfDate. Se identifica el HWND por PID y título propio (no una ventana
auxiliar). El diagnóstico inicializa Vulkan oculto y muestra inactivo
tras Ready. Se aborta si la ventana obtiene foreground; no se altera el
comportamiento de la ventana normal ni se fuerza el foco de otra app.

RTX 3060, Vulkan 1.4.341, validation: una pasada completa 1600x900,
rebuild 1600x900, 884x461, 1084x611, 0x0, 1084x611 restaurado y cierre.
Cinco PNG reales con mapa local activo. Comparación de sombra de manija
y región de control: 3096 muestras idénticas inicial/rebuild y 1444
idénticas antes/después de minimizar (sin afirmar igualdad de toda la
imagen, nieve dinámica). El verificador es utilizable offline:

    .\tools\validation\window\nieves_cycle_pixels.ps1 -EvidenceDir <directorio-de-prueba>

Varias otras pasadas se detuvieron por activación inesperada durante el
replay, sin concluir resize. La variante de ventana al fondo no lo resolvió
y fue retirada. Por tanto la ruta gráfica de resize quedó demostrada en
una pasada, pero la no activación de Nieves sigue intermitente: no lanzar
sesión larga mientras el usuario está en Blender. Faltan reproducción
estable sin activación y prueba prolongada; no declarar beta.

### Pruebas de archivos con TEMP bloqueado

Windows de Eddi reprodujo PermissionDenied (código 5) en la primera
escritura de la prueba de ruinas bajo AppData/Local/Temp. La prueba
crea ahora un directorio único junto al ejecutable de test de Cargo,
escribe, verifica, reemplaza, comprueba que no queda temporal, limpia
y rechaza JSON parcial. El test de proyecto WGPU usa la misma política
de scratch de build. No se cambian permisos del sistema, no se omite
la prueba y el escritor de partidas de producción no cambia.
## P4C — Software RT (sin RT Cores)

Corte estático y optativo en [SOFTWARE-RT.md](SOFTWARE-RT.md). BVH real
sobre la geometría del visor GLB, reflejos más allá de SSR, sombra
direccional y raster de retorno idéntico. RTX3060 720p: 1248 muestras
ocultas, 1066 mate sin cambios y 750 de sombra; carta PBR 11.140 triángulos,
dos pasadas p95 GPU 0,79/0,80 → 2,26/2,26 ms. No declara beta ni path
tracing general; siguiente BVH separado de pose, sectores/dinámica,
materiales y presupuesto en Nieves. No requerir extensiones de RT ni
RT Cores (elección de Eddi).

### P4D.1 - BVH separado de pose
Binding 9 SSBO fragment-only exclusivo SWRT; binding 0 paleta vertex-only.
Gate 158 pruebas ash, SPIR-V sin instrucciones RT dedicadas, regresión
real 1248 hits ocultos, 1066 matte idénticas, 750 sombras, raster
retorno idéntico; rig mixto conserva los dos clips. Evidencia y límites en
SOFTWARE-RT.md. P4D.2 (rig receptor + props estáticos) pendiente.
