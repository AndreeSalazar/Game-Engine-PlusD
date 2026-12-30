# LV-TEMPORAL-CLOCK-01 - reloj soberano de examen C03
29 diciembre 2026, Eddi Andreé Salazar Matos. Laboratorio; no cambia la partida normal.
Base c49a2b7. Ley L12: identidad temporal de cuadro, no tiempo del equipo.

## Cambio acotado
Antes, el fixture LV-LIFECYCLE-QA fijaba el input y el número de cuadro,
pero fuera de replay la composición consultaba elapsed_seconds del pipeline.
La sesión también usaba Instant::now(). A/A del modo anterior podía variar.
Ahora el fixture explícito valida título, 108 cuadros, modos LV, entrada fija,
readback y directorio vacío, y publica validation_frame=Some(n);
render_seconds = n/60, sin consultar reloj de pared. Sólo este fixture
estático usa session.advance(0.0), conserva sus transiciones de geometría
y cámaras programadas por fase. Reintentar el cuadro conserva el tiempo.
Reloj normal y replay previo intactos cuando validation_frame=None.
No se congela el juego ni se desactivan efectos en una partida. No afirmar
determinismo de todos los relojes de futuros escenarios dinámicos.

## Control físico ABBA
RTX 3060, 1280x720, LV12, 108 cuadros por toma, 18 capturas,
Vulkan validation + sync, lectura de diagnóstico al final del cuadro.
A0: copias de historia; B2: alias con pipeline compartido.
A0/B2/B2R/A0R; cuatro ejecuciones correctas. Modo1 adicional no ejecutado
porque Blender volvió a estar activo. Ninguna prueba de rendimiento.

| Comparación | Pares | Exactitud mínima RGB | Diferencia máxima |
|---|---:|---:|---:|
| A0/A0R |18|100%|0/255|
| B2/B2R |18|100%|0/255|
| A0/B2 |18|100%|0/255|
| A0R/B2R |18|100%|0/255|

72 comparaciones, ninguna diferencia RGB ni VUID/Validation Error registrados.
Reloj cuadro 0=0, cuadro107=1.783333302s en ambos modos.
Por primera vez control y candidato reproducibles al píxel en este recorrido.
Pruebas locales de cambio de geometría/visibilidad/ventana de índices/retiro/
recarga y cámara móvil de este fixture: VERDE LOCAL C02/C03; no prueba
fractura jugable, lluvia, streaming, resize forzado, teletransporte ni C03 global.
Repetir 1080p y escenarios jugables con sus propios relojes; C06 pendiente.
68 backend + 163 binario = 231 pruebas aprobadas, 1 microbenchmark ignorado.
Clippy backend/binario -D warnings, check sin preview y Release aprobados.
Evidencia privada LV-TEMPORAL-CLOCK-01/comparisons.json y logs.
No promover candidatos gráficos globales.
