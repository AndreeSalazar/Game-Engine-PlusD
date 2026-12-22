# Visor GLB estático · Vulkan

**Hace:** revisa una malla GLB por ruta, sin copiarla al workspace ni tocar su
fuente. **Consume:** GLB estático, mallas opacas o MASK y texturas integradas. **Entrega:**
visor, dos distancias, iluminación neutra y una luz nocturna tipo Andén, más
una vista de albedo. **Existe** para separar fallos de cámara, geometría,
textura e iluminación. **Dueños:** app ash en src/vulkan/nieves/glb_view.rs,
atlas existente de props y presentación Vulkan. No incorpora un renderer
ni una copia del importador.

## Arranque

El visor es un carril de prueba, no una escena de XENOFALL. F1 cerca, F2 lejos,
F3 cambia la luz, F6 aísla albedo, flechas orbitan y Esc cierra.

    cargo run --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan -- --visor-glb 'C:/ruta/modelo.glb'

Para capturas automáticas:

    $env:PLUSD_VK_VALIDATION = '1'
    cargo run --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan -- --visor-glb 'C:/ruta/modelo.glb' --capturas 'No incluye/revision-glb-nueva'

El padre del directorio de capturas debe existir. La carpeta de salida debe
ser nueva. Un GLB inválido se rechaza antes de abrir ventana o crear esa carpeta.
El informe aparece solo si se terminan todas las capturas. Los archivos PNG
salen de la swapchain, no de la pantalla del escritorio.

Integración del lanzador:

    .\tools\plusd.ps1 -Offline -Run -Backend ash -Model 'C:/ruta/modelo.glb' -CaptureDir 'No incluye/revision-glb-nueva'

El lanzador vuelve a superar la revisión estructural y las pruebas de Vulkan
nativo. El control de 1000 líneas sigue vigente. El comando Cargo de arriba
sirve para ejecutar solo este carril con dependencias fijadas.

## Ciclo real de ventana (Windows)

    .\tools\validation\window\vulkan_glb_window_cycle.ps1

Usa la carta PBR versionada, valida Vulkan, abre el mismo visor con una ventana
redimensionable sin pedir activación, cambia dos tamaños, minimiza, restaura
y cierra. Verifica tamaños presentados y ausencia de mensajes de validación.
El modo `--ciclo-ventana` también inyecta una reconstrucción del tamaño
actual después del primer cuadro para ejercitar recursos reales; no afirma
que el controlador haya emitido OutOfDate espontáneamente. No combina
capturas fijas y ciclo. Registro en target/vulkan-glb-window-cycle/native-cycle.log.

Prueba verificada en RTX 3060 / Vulkan 1.4.341: tamaños renderizados
1280×720, 884×461 y 1084×611; suspensión 0×0, restauración y cierre correcto.
No se observó activación del visor en las comprobaciones. La prueba CPU
también verifica SUBOPTIMAL tanto de adquisición como de presentación.

## Máscara alfa (MASK)

    .\tools\validation\assets\glb_mask_test.ps1

La prueba genera una carta sintética sin assets de terceros. Conserve el
contrato de glTF: OPAQUE ignora el alfa; MASK multiplica por el factor
del material y compara el umbral. La distancia al umbral se codifica en
el alfa lineal del atlas (cuantización de 8 bits; bordes filtrados
aproximados). La variante de sombra utiliza el mismo vertex shader y
las mismas coordenadas de atlas que el color, con interfaz específica;
el pipeline opaco conserva su fragmento de profundidad sin lectura de alfa.

RTX 3060: 5 partes, 2 MASK, captura neutra/nocturna/albedo; cero mensajes
de validación en la prueba final. Muestreo determinista del framebuffer:
100% rojo opaco, 64,2% verde con factor 1, 29,9% azul con factor 0,5; el
fondo aparece en los huecos. La sombra recortada es técnicamente funcional;
falta cerrar calidad de penumbra, estabilidad de la sombra y recorte
del atlas general de Nieves. BLEND se mantiene rechazado.

## Perfil sin capturas

    .\tools\profiling\vulkan_glb_profile.ps1 -Frames 1800 -LimitFps 60

El perfil usa el mismo GLB público, iluminación nocturna a 1280×720 y ventana
fija inactiva. Calienta 60 cuadros, mide los siguientes N y drena la última
consulta con un cuadro adicional. No escribe PNG ni cambia el modelo. La
opción `-Unpaced` mide sin límite; con límite, los intervalos incluyen la
espera voluntaria. `-Release -WithoutValidation` es el modo para comparar
rendimiento, separado de las pasadas de seguridad. Para sesiones largas,
selecciona hasta 120000 cuadros y un timeout apropiado.

`profile.json` separa carga CPU del asset, subida, intervalos de cuadros,
tiempo de pared de la llamada de dibujo y timestamps GPU por pase, con
p50/p95/p99 y trazas individuales. El timestamp leído en un cuadro pertenece
al anterior. `resources.json` registra memoria residente y privada del
proceso, más VRAM **global** del adaptador si existe nvidia-smi. No se
atribuye la memoria global a PlusD ni se interpreta como latencia de pantalla.

Primeras mediciones de depuración con validación activa en RTX 3060 (carta
PBR, 11140 triángulos, 8 texturas):

| Pasada | Cuadros | P95 entre cuadros | P95 de suma GPU | Tiempo total |
| --- | ---: | ---: | ---: | ---: |
| Sin límite | 1200 | 3,44 ms | 2,89 ms | 3,89 s |
| Límite 60 FPS | 1800 | 17,55 ms | 6,09 ms | 33,31 s |

En la segunda, después del arranque y antes del cierre, la memoria privada
del proceso estuvo entre 259,04 y 260,04 MiB (46 muestras).
La VRAM global fluctuó con las demás aplicaciones; no permite afirmar
ausencia de fugas de GPU. Ninguna pasada equivale a un benchmark de
juego completo ni a la prueba de 30 minutos todavía pendiente.

## Contrato y prueba de salida

Usa plusd-assets y el atlas de props existente: color base, normal y
metallic/roughness. De 1 a 64 partes; rig, clips y transparencia mezclada (BLEND) no
se admiten. MASK está disponible en el visor. Occlusion y emisión por textura no se reproducen. La luz tipo
Andén es un preset de inspección, no el escenario del juego. La luz neutra
desactiva efectos de composición; la toma nocturna los conserva. F6 verifica
los colores importados sin iluminación del modelo.

Se verificó el visor con una carta PBR versionada en CPU, un GLB inválido y
un busto privado sin copiarlo a Git. Windows, RTX 3060, Vulkan 1.4.341,
validación solicitada. Cinco PNG a 1280×720; 62 819 triángulos, 17 partes y
3 texturas. Pruebas nativas con Cargo offline; una prueba de Nieves necesita
TEMP/TMP escribible en el entorno de ejecución. No se afirma validación de
otros equipos ni animación. El ciclo automatizado de ventana está documentado arriba.

## Inspección de rig (primer carril GPU)

    .\tools\validation\assets\glb_rig_test.ps1

El visor admite un GLB con un nodo de malla skinned y un clip seleccionado
LINEAR de traslación/rotación. Usa los vértices de bind y el atlas existente;
Rust evalúa Animator, construye matrices pose * inverse_bind (12 floats por
joint/pose), cuantiza los cuatro pesos a UNORM16 y valida con Skin CPU.
La malla y paleta se suben una vez; el vertex shader interpola la paleta
por tiempo y deforma la geometría tanto en color como en profundidad.
El encuadre contiene todos los extremos de las poses muestreadas. No hay
re-upload de vértices por cuadro. Para inspección interactiva, el clip se
repite; con --capturas se fijan 0, mitad y vuelta al inicio, más mitad con luz.

    target/debug/plusd-vulkan.exe --visor-glb tests/fixtures/rigged-two-joint.glb
    target/debug/plusd-vulkan.exe --visor-glb tests/fixtures/rigged-two-joint.glb --capturas 'No incluye/rig-nuevo'

Límites deliberados: 1..2048 joints, 2..4096 poses, muestreo de al menos
30 Hz (intervalos pares), 0.001..136 s, máximo 8 millones de vértices x poses
y 16 millones de words. Se rechazan clips múltiples sin selección explícita, STEP, skin sin clip,
animación de nodos sin skin y vértices compartidos entre
materiales o sin material. BLEND sigue fuera del importador. La interpolación
lineal de matrices y normales del actor es una aproximación, no una prueba
de todos los rigs, pesos, escalas, tangentes ni animaciones de Blender.
Perfil y ciclo de ventana automatizados siguen limitados al visor estático.

RTX 3060 / Vulkan 1.4.341 con validation, 1280x720, GLB original de dos huesos,
clip Bend 1 s, 31 poses: 1426 muestras de raíz inferior permanecen idénticas;
centro de la placa superior se mueve -139.97 px horizontal, +132.82 px vertical;
PNG inicial y retorno idénticos por SHA-256. La pequeña superposición de
placas coplanares a mitad del clip es del fixture, no un modelo de personaje.
La prueba también comprueba el contrato de paleta CPU y rechaza STEP y pesos
nulos. No mide calidad de sombras animadas, locomoción, ni skinning general.

## Diagnóstico SSR opaco (opt-in)

    .\tools\validation\assets\glb_ssr_test.ps1
    target/debug/plusd-vulkan.exe --visor-glb modelo.glb --capturas-ssr 'No incluye/ssr-nuevo'

Solo visor estático. Cámara fija elevada; produce ssr-base, ssr-material
(R metalness, G roughness, B elegibilidad), ssr-confidence y ssr-preview.
El fixture es original, con metal pulido, mate y una placa roja. El preview
no cambia la configuración normal. La prueba RTX 3060 verifica 646 muestras
reflectivas, +135.85 R promedio, y 592 miss/589 mate idénticas al render base.
Los números describen una prueba controlada, no calidad de producción.

### Ciclo de ventana sincronizado con presentación real

    .\tools\validation\window\vulkan_glb_window_cycle.ps1 -UseExistingBuild -ReadyDelayMs 2500

La prueba espera la presentación posterior al rebuild inyectado, cada tamaño
físico realmente presentado, 0x0 y la presentación restaurada antes de enviar
la siguiente acción. Lee stdout/stderr de forma asíncrona, conserva el log,
comprueba no activación mientras espera y mantiene el timeout de cierre.
El retraso de prueba afecta solo al primer cuadro del visor de diagnóstico
(0..5000 ms); no bloquea el event loop ni afecta al juego normal.
RTX 3060, validation: primera espera 2515 ms con demora 2500 ms, después
884x461, 1084x611, 0x0, restauración y cierre PASS; repetición sin demora
PASS. Una variante descartada bloqueaba el hilo y detectó activación de
ventana; no se conservó ni se ocultó el fallo. No reproduce espontáneamente
OutOfDate ni prueba una sesión de juego prolongada.

## Rig con pesos mezclados y selección de clip

    target/debug/plusd-vulkan.exe --visor-glb tests/fixtures/rigged-mixed-two-clips.glb --clip 'Bend and shift' --capturas 'No incluye/rig-bend-nuevo'
    target/debug/plusd-vulkan.exe --visor-glb tests/fixtures/rigged-mixed-two-clips.glb --clip Lift
    .\tools\validation\assets\glb_mixed_rig_test.ps1

Se añade fixture original conectado (seis vértices, cuatro triángulos, dos
joints), pesos 100/0, 50/50 y 0/100, textura tricolor de base y material PBR
opaco, clips Bend and shift (rotación 60° y traslación de punta) y Lift
(traslación de raíz 0.6 m), ambos de un segundo. Para GLB con varios clips,
`--clip` es obligatorio antes de otras opciones; nombre exacto y único.
Con un clip se mantiene el comportamiento previo. Sin selección o nombre
inválido no se crea el directorio de capturas. No se admiten STEP, múltiples
skins ni cambios de clip en vivo en este carril. MASK dispone de la prueba posterior.

CPU: decodificación del paquete real UNORM16/matrices 3x4 coincide con
las posiciones analíticas de ambos clips, incluidas las dos influencias
50/50 (0x80008000, normalización en shader), inicio y regreso. GPU RTX 3060
1280x720 validation: textura conserva bandas. Bend mueve el centro naranja
-47.21/+93.20 px y azul +50.40/+4.72 px; Lift mueve todas las bandas hacia
arriba 140..148 px sin desplazamiento horizontal relevante. PNG inicial y
retorno idénticos en ambos clips. Cada clip usa sus propios bounds de
encuadre; no comparar coordenadas absolutas entre clips. La lit capture
permite inspección pero todavía no certifica las sombras animadas ni
normal de piel, IK, transición o locomoción.

## Sombra direccional de rig y recorte MASK animado

    .\tools\validation\assets\glb_rig_shadow_test.ps1
    target/debug/plusd-vulkan.exe --visor-glb tests/fixtures/rigged-mixed-two-clips.glb --clip 'Bend and shift' --capturas-sombra-rig 'No incluye/rig-sombra-nueva'

Modo diagnóstico exclusivo de rig. Amplía el receptor del visor y fija cámara
oblicua elevada, luz y tiempos 0/mitad/retorno. Tres PNG de visibilidad de
sombra (vista 13) y tres de color con composición/sombras habilitadas;
el visor normal conserva su iluminación. Se observan solo píxeles del suelo
debajo de ambas siluetas, no sombras confundidas con el color de la malla.

MASK de rig ahora admitido: el atlas conserva el umbral glTF y el caster
prop-mask usa exactamente los mismos vértices skinned, material y UV que
el color. La prueba genera una variante de la tira original (bandas con
alfa 0/255); no altera el fixture opaco versionado. En RTX 3060 / Vulkan
1.4.341, 1280x720 con validation: 1703 muestras de sombra en movimiento;
963 pasan a luz (+54.74 niveles de luminancia promedio), 255 pasan a sombra
(-53.94), control de suelo sin cambio. Recorte produce 781 huecos iluminados
al inicio y 447 a mitad, sin sombras nuevas fuera de la cobertura opaca
en las regiones medidas; conserva 37.2/39.0% de muestras fuertemente oscuras
por el filtro de penumbra, y 52.8/50.1% de color de la tira. Los PNG iniciales
y retorno coinciden exactamente en ambas variantes y ambos pases.

No certifica sombras locales de personaje, transparencias BLEND, todos los
umbrales de alpha, piel ni estabilidad durante una sesión prolongada.
