# LVC V4 — transición opaca real mediante máscara complementaria
31/12/2026. Autor Eddi Andreé Salazar Matos.

## Contrato
Piloto V3 habilitado con PLUSD_LVC=1 + PLUSD_STREAM_ASYNC=1, y nuevo
PLUSD_LVC_FADE=1. Sin este último, V3 mantiene sustitución atómica exacta.
Sin LVC, permanece el runtime legacy. No se cambian assets ni binario oficial.

- Solo cadena authored 438 completamente opaca y estática, sin atlas,
  sin ventana de índices, ojos indirectos ni world light enlazado.
  La malla anterior y la candidata permanecen en GPU; una sola pareja
  por carril. Id reservado de presentación distinto de la capa lógica.
- Controller::ready + advance por reloj real, smoothstep de 200 ms
  y delta máximo 50 ms ante atascos. La fase no depende de distancia
  recorrida ni de FPS fijo; nueva demanda durante fade no crea tercera malla.
- Máscara Bayer 8x8, 64 niveles de umbral. Ambos dibujos reciben el
  mismo entero q. Outgoing conserva muestras >=q, Incoming <q. Para los
  píxeles donde ambas superficies tienen cobertura se elige exactamente
  una. No se garantiza cobertura coincidente en todos los contornos;
  donde las siluetas difieren la transición añade/quita cobertura.
- En geometría raster normal y planar normal, se multiplexa el entero
  en el push word 68 existente, sin ampliar el límite de 128 bytes ni
  cambiar terrain.vert. Solo dos dibujos afectados; se restaura el modo
  original antes de cualquier otro draw. Dither se evalúa al final del
  fragmento, después de derivadas. Sin mezcla alfa de profundidad.
- Sombra mantiene el caster saliente completo durante fade y sustituye
  al final (una sola sombra, no crossfade de sombra). Planar normal usa
  la misma regla en sus propias coordenadas. Cine, VRS planar, modos de
  diagnóstico y RVS live conservan el saliente o rechazan el fade; su
  integración visual precisa banco independiente.
- Pixels 438 en transición marcan motion.w=-2 para rechazo local de
  historial en composición. Al publicar nueva malla se invalida el
  historial previo una vez. Debe medirse efecto de TAA/reflejos/sombras
  en escenas complejas y el coste de la nueva lectura local.
- Al acabar, candidato se mueve al ID original sin otra subida. El
  antiguo entra al mismo propietario de retiro de V3 y conserva reserva
  hasta completar valla. Máximo payload de la pareja <=8 MiB.
- Si falta candidato o falla preparación, queda la base. Mantener
  V3 sin fade como respaldo; no promover automáticamente como ruta del juego.

## Validación física, candidato Release RTX 3060
Tres ejecuciones independientes a 1280x720, cap60, 240 cuadros cada una.
Capturas intermedias y comprobación de existencia de representación cada cuadro.
Primero, salto de cámara y colores QA rojo/verde/azul deliberados para
identificar propiedad por píxel; no son texturas artísticas del juego.
Segundo, recorrido gradual con RGB idéntico en las tres calidades.
Tercero, control V3 sin fade con el mismo binario.

| Examen | Cambios | Cuadros de mezcla | Duración observada aproximada |
|---|---:|---:|---|
| Saltos y tags | 3 | 23 | 212,1 / 217,8 / 203,7 ms |
| Acercar/retirar gradual | 4 | 31 | 218,7 / 207,4 / 213,3 / 213,6 ms |
| V3 atómico | 3 | 0 | sin fundido |

Duración: timestamp de submit del primer cuadro mezclado hasta evento
defer del antiguo, medida de trazas de CPU/valla; no latency display.
Los PNG y sincronización diagnóstica alteran el pacing, no benchmark FPS.
Los cuatro checkpoints en cada caso 32/128/512/32 triángulos. En gradual,
paso extra por medium al retirar. Diez swaps y diez retiros cotejados.

Prueba de cobertura de GPU: ROI interior 32x32, cobertura común.
- Frame 66, q=35: 464 pixels del saliente, 560 del entrante.
- Frame 126, q=37: 432 pixels del saliente, 592 del entrante.
- 0 ambiguos en los 2.048 pixels examinados, exactamente q/64. No extrapolar
  esta exactitud a siluetas, vidrio, partículas, sombras o escenas completas.

    cargo build --release --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan
    python -B tools/validation/lvc_vulkan_fade.py . target/release/plusd-vulkan.exe "No incluye/LVC/fade-test"
    python -B tools/validation/lvc_vulkan_fade.py . target/release/plusd-vulkan.exe "No incluye/LVC/fade-gradual" --gradual
    python -B tools/validation/lvc_vulkan.py . target/release/plusd-vulkan.exe "No incluye/LVC/atomic-control"

Pillow 12.3.0 en el análisis PNG. Evidencia local result.json:
- VulkanFadeFinal-20261231-110844-135: SHA256 AE222ED4B8BAC885F6069925699FB0B72F76B8D644160C2991B8CE5E24ACA0A6.
- VulkanFadeGradual-20261231-110822-473: SHA256 70C07F0D4E6806DE7269CDBB41001A8E938163A1D82F9BF44C630EC19B6F09AF.
- VulkanAtomicControl-20261231-110849-112: SHA256 F701AE5A14CEEA7C35281030B3E5D122FBD9B66325EB871D789F0B41217122FA.
Sin errores de validación detectados. 338 pruebas aprobadas y una ignorada,
Clippy del binario sin warnings y estructura correcta.

## V5
Variantes reales de autor en Blender (titán lejano, edificios), varios
objetos con relevancia/presupuesto compartido y prioridad de colisiones.
Pruebas de presión, giro brusco durante fade, resize, TAA, reflejos de
suelo mojado y comparación de pacing real. No activar producción antes
de esas pruebas de escala.

V5.1: [Director inteligente y presupuesto común](LOADING-14-LVC-DIRECTOR.md), banco real multicapas.
