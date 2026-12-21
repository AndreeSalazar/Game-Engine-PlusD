# Visor GLB estático · Vulkan

**Hace:** revisa una malla GLB por ruta, sin copiarla al workspace ni tocar su
fuente. **Consume:** GLB estático, mallas opacas y texturas integradas. **Entrega:**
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

El guardián del lanzador sigue bloqueado por el límite previo de 1000 líneas
en cinco módulos de Nieves/destrucción; no se omitió ni cambió ese control.
El comando Cargo de arriba ejecuta solo este carril con dependencias fijadas.

## Contrato y prueba de salida

Usa plusd-assets y el atlas de props existente: color base, normal y
metallic/roughness. De 1 a 64 partes; rig, clips, transparencia y máscaras no
se admiten. Occlusion y emisión por textura no se reproducen. La luz tipo
Andén es un preset de inspección, no el escenario del juego. La luz neutra
desactiva efectos de composición; la toma nocturna los conserva. F6 verifica
los colores importados sin iluminación del modelo.

Se verificó el visor con una carta PBR versionada en CPU, un GLB inválido y
un busto privado sin copiarlo a Git. Windows, RTX 3060, Vulkan 1.4.341,
validación solicitada. Cinco PNG a 1280×720; 62 819 triángulos, 17 partes y
3 texturas. Pruebas nativas con Cargo offline; una prueba de Nieves necesita
TEMP/TMP escribible en el entorno de ejecución. No se afirma validación de
otros equipos, animación ni pruebas manuales de redimensionar/minimizar.
