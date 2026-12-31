# LVC V5.1 — Director inteligente de varias representaciones (31/12/2026)
Autor Eddi Andreé Salazar Matos.

## Jurisdicción
El crate plusd-lvc/priority.rs decide prioridades de calidad; el host
lvc_runtime/director.rs compone los controladores con el mismo Cache de
Loader; Vulkan sigue dueño de sus recursos y retiros. Activación piloto:
PLUSD_LVC=1 + PLUSD_STREAM_ASYNC=1 y PLUSD_LVC_FADE=1 para fundido V4.
Sin flags no se cambia el juego. No modifica datos oficiales.

1. Prioridad visual por error proyectado de autor en píxeles y huella
   conservadora AABB en pantalla; no ordenar por distancia sola. La calidad
   de un mismo objeto sigue aumentando al acercarse. Un objeto gigantesco
   lejano puede merecer antes la carga de detalle que uno pequeño próximo.
2. Frustum conservador en tres dimensiones. Delante y visible/potencial
   primero; previsión visible después; fuera de vista requiere solo base
   si tampoco será visible en la previsión. No confundir con oclusión real.
3. Proyectar huella y error desde cámara precedente de Vulkan: focal,
   dimensiones físicas y profundidad mínima de ocho esquinas. Una caja
   que corta plano de cámara es conservadoramente próxima.
4. Ganancia de calidad aproximada = reducción de error en píxeles
   multiplicada por raíz del área proyectada estimada. Desempate por ID;
   no es medición de píxeles humanos ni clasificador neuronal.
5. Predicción acotada de traslación 0,25 s, hasta 8 m y yaw corto usando
   Linterna Vectorial. Descarta discontinuidad de posición >8 m y dt
   fuera de 1–100 ms; no anticipar giros arbitrarios ni teleport.
6. Tope de piloto 16 cadenas; cada base <=1 MiB fuente, total fuente
   inicial <=4 MiB. Las bases se admiten primero y permanecen aunque el
   objeto no esté en cámara. En caso de base inválida, fallback legacy.
7. Presupuesto de payload común <=8 MiB y limitable a un valor inferior
   por PLUSD_LVC_CAP_BYTES. Suma de todos los activos, candidato y
   residencia antigua hasta valla. Reserva adicional para poder demover
   a low. No se confunde con la reserva real de otros subsistemas/VRAM.
8. Una cola de transición entre todos: un candidato, un fade, un retiro.
   Reutiliza workers de Loader, prioridad ordinaria de sectores primero.
   Si high no cabe considerar medium, sin forzar carga ni borrar base.
   Candidato obsoleto se descarta tras completar el job. Bajo presión
   prolongada de staging/GPU se libera lo preparado y se reintenta
   después de 250 ms; solicitud CPU rechazada reintenta tras 50 ms.
9. Al cambiar demanda se conserva la transición V4 admitida; no abre una
   tercera representación. Liberación solo tras comprobar fence real.
10. Estado de juego, audio y colisiones son independientes. No usar
    visibilidad para decidir simulación ni geometría colisionable.
11. Si presupuesto insuficiente para una promoción se permite democión
    priorizada, que libera margen antes de intentar el nuevo detalle.

## Examen físico (RTX 3060, Release, 1280x720, cap60)
Tres prismas authored ASH2 originales, no assets de VOID WORLD:
- ID0 radio 1 m, centro (-3,0,-12), pequeño cercano.
- ID1 radio 15 m, centro (10,0,-100), dominante lejano.
- ID2 radio 7 m, centro (0,0,50), atrás inicialmente.
Cada uno tiene 32/128/512 triángulos. En cuadro 120 se gira 180°.
Las tres identidades poseen representación válida en los 240 cuadros.
No se mide FPS. No se afirma aún escala de 16 ni equivalencia artística.

| Perfil | Orden de selección | Frente (ID0/1/2) | Tras giro | Pico payload |
|---|---|---|---|---:|
| 8 MiB | 1M,0M,2M,0L,1L | M/M/L | L/L/M | 33.824 B |
| 20.000 B | 1M,1L,2M | L/M/L | L/L/M | 18.464 B |

La calidad M satisface el umbral de error dado en este banco. No forzamos
alta por tamaño sin necesidad. En presión se comprueba la decisión inversa:
demover la malla detrás antes de mejorar la ahora dominante. Las bases no
se liberan por girar. Ocho swaps, ocho retiros reales por fence y nueve
archivos ASH2 intactos. Los 20.000 B son un cap de payload deliberado,
no saturación real de VRAM. 45,4% menos pico de payload en este banco
a cambio de no promover el pequeño; no es un ahorro general de FPS.

Control V4 una cadena: otros 240 cuadros, tres cambios 32/128/512/32,
23 cuadros mezclados, dos regiones GPU de 1024 píxeles con propiedad
exacta q/64 (576 y 416 pixels nuevos; 0 ambiguos). Total 720 cuadros,
11 retiros. 341 pruebas (15 LVC, 38 Loader, 205 app, 83 backend, una
ignorada). Clippy crate/binario y puerta de estructura aprobados.

    cargo build --release --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan
    python -B tools/validation/lvc_multi.py . target/release/plusd-vulkan.exe "No incluye/LVC/multi-nuevo"

Evidencia local:
- Multi-20261231-111531-930/result.json, SHA256 8C6F3714C3A18DBA325A678BF25BAA1C5CDA6BC06358D23F702B5DC71062A903.
- V5-Single-20261231-111608-338/result.json, SHA256 D88C5B0DDDD9B0301974D51FC6D3C4007BB7F20CD0274C33EC3A78689BCF3413.

## Siguiente
V5.2 assets de Blender reales, distancias y múltiples materiales, calidad
de silueta, agua/sombras complejas, escena con más objetos, presupuesto
global real de MASTER por heap, sin perder deadlines. V6 medir pacing
y promover solo cuando la diferencia artística y coste lo justifiquen.

V5.2: [reglas artísticas y 16 cadenas Blender verificadas](LOADING-15-LVC-BLENDER.md).
