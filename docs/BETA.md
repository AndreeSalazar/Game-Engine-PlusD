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

## Próximo orden de ejecución

1. Cerrar P1: tres módulos todavía sobre límite en el árbol de trabajo observado (fracture_asset, fracture_lab, nieves/mod); se conservan los cambios previos del árbol de trabajo. Repetir herramientas y pruebas de ciclo de ventana.
2. Cerrar importación de una pieza articulada y material recortado; Blender es el taller, PlusD valida y presenta.
3. Perfil y regresión gráfica (P0/P3/P4): no aumentar efectos hasta tener temporal y sombras comparables.
4. Integrar una misión corta y empaquetar la beta de Windows. P6 se mide sólo a la escala de esa misión.

Para comandos y detalles de cada requisito, consultar [ROADMAP.md](ROADMAP.md), [QUALITY-BASELINE.md](QUALITY-BASELINE.md) y [ORGANIZACION.md](ORGANIZACION.md).
