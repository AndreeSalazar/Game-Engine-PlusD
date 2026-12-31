# LVC 0.1 — LOD Vectorial Continuo (31/12/2026)
Autor: Eddi Andreé Salazar Matos. Contrato independiente de Rust, sin
dependencias de terceros, sin unsafe. Consumidor: plusd-lvc-exam compone la
hoja LVC con el inspector existente de plusd-loading. No altera render,
GameLogic, colisiones, audio ni ejecutable oficial.

## Leyes del carril
1. Una identidad lógica, una referencia de calidad alta y variantes reales de autor.
2. Cada variante conserva sistema de coordenadas, pivote y material compatible.
3. Error geométrico medido o acotado en metros contra la referencia; no inventar detalle.
4. Error proyectado aproximado en píxeles con altura física de viewport, FOV y
   profundidad cercana de la envolvente. El productor debe aportar cotas conservadoras.
5. El tamaño físico y el error importan más que distancia sola; un titán lejano
   puede necesitar alta calidad. Linterna Vectorial prioriza demanda visible/predicha.
6. Histéresis: ascenso por encima de 2 px, descenso solo dentro de 1 px (perfil de
   diagnóstico, no umbrales universales). Predicción solo aumenta la demanda.
7. La representación activa permanece hasta que la variante candidata está preparada.
8. No admitir una transición sin presupuesto simultáneo para ambas variantes.
   Loader/MASTER debe entregar presupuesto por heap, RAM y trabajo global.
9. Generación y tier identifican una solicitud; descartar respuesta obsoleta.
   Cancelar solo tras confirmar que no hay recurso pendiente.
10. Preparación CPU, upload GPU y disponibilidad por sincronización son pasos distintos.
11. Transición temporal 200 ms por defecto, independiente de velocidad de cámara;
    avance acotado 50 ms por cuadro tras un stall. Ningún salto invisible prometido.
12. Mezcla smoothstep; máscara complementaria de referencia para superficies opacas.
    La equivalencia de cobertura geométrica no la garantiza la máscara.
13. No retirar el anterior hasta concluir transición; conservar reserva hasta
    confirmación del último fence consumidor. No liberar en caliente por giro.
14. Solicitudes serializadas por objeto, sin saltos de generación; cambios bruscos
    actualizan demanda, no reinician fade ni producen una tercera variante simultánea.
15. Un budget insuficiente conserva representación; no promete máxima calidad instantánea.
16. Contenido legacy de una sola calidad sigue intacto. Sin sombra/reflejo/colisión
    divergentes; materiales transparentes y siluetas requieren un carril específico.
17. VRS y RVS son complementos: VRS cambia frecuencia de sombreado; RVS reconstruye
    componentes visuales; LVC selecciona representaciones de autor y referencia.
18. Ningún resultado de laboratorio permite declarar FPS, VRAM real o ausencia de popping.
    Exigir comparación física Vulkan de marcha, carrera, giro, teletransporte,
    presión de memoria, sombra, temporalidad y reflejos.

## Banco CPU con geometría real
tools/validation/lvc_reference.py genera tres prismas poligonales anidados de
radio 15 m, misma forma de referencia, ASH1 con 32/128/512 triángulos
y cotas de error a partir de la sagita más tolerancia de float32.
El inspector usa coste tipado real de archivos; no hace decode ni upload.
El controlador ejecuta un recorrido progresivo y otro con cambios bruscos;
1200 cuadros por modo a 60 Hz simulado; disponibilidad y fence simulados.
Sin ventanas ni modificación del contenido de VOID WORLD.

    cargo test --offline -p plusd-lvc
    cargo build --offline --no-default-features --features vulkan-preview --bin plusd-lvc-exam
    python tools/validation/lvc_reference.py target/debug/plusd-lvc-exam.exe "No incluye/LVC/nuevo-examen"

## Puertas pendientes
- V2: contrato de variantes del manifiesto, validación de mallas completas,
  materiales, pivotes, cotas y cadena original; integración con reserva global.
- V3: preparar candidatos mediante Loader con ID de recurso aparte, conservar
  la base, activar y retirar con fence reales; sin cambiar carril de GameLogic.
- V4: aplicar máscara complementaria en raster nativo de Vulkan, sombras y
  reflejos coherentes; silueta, transparencia, reproyección temporal y dither
  con semilla estable. Comparativa visual slow/fast y control de VRAM.
- V5: variantes reales de Blender de un titán/entorno y prueba en VOID WORLD.

## Resultado
49 pruebas CPU aprobadas (11 LVC + 38 Loader), Clippy LVC y consumidor
sin advertencias, puerta estructural aprobada. 2.400 cuadros simulados:
trayecto gradual 4 cambios, saltos 9 cambios, 143 cuadros de mezcla total.
ASH1 1.620/6.228/24.660 bytes; payload GPU estimado 2.696/10.376/41.096
bytes. Pico simultáneo 51.472 bytes, dentro del límite declarado.
La referencia baja tiene 93,75% menos triángulos que la alta en este banco.
La prueba no mide render, latencia, VRAM real ni garantiza ausencia de popping.
Evidencia local: No incluye\LVC\20261231-104845-995/result.json, SHA256 CB2AE70FE0EA5DB06CFC2D8CCF3F97062D7B532D28B9264C3B895D7A3AE7C850.

V2: [cadena de autor y validación real de Loader](LOADING-11-LVC-MANIFEST.md). Pendientes admisión global y sustitución runtime.
