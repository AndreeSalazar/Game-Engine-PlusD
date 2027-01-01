# World Life 0.4 — eventos, audio espacial y VFX

Autor: Eddi Andreé Salazar Matos. Fecha: 2026-12-28.

## Contrato

Receta world_life.version: 4 conserva un kaiju por laboratorio y añade
effects: activity y voice (PCM16 local, rutas contenidas); activity_bone,
voice_bone; activity_offset/voice_offset normalizados [-1,1] sobre la
envolvente del hueso; medium dust/spray/wind/pressure; reference_m,
activity_phase_s, voice_phase_s y voice_cooldown_s. Las escenas 0.1–0.3
mantienen su comportamiento. No se introducen assets del juego en el motor.

- El mundo emite al tick de simulación (120 Hz) un ID, origen, tipo,
  intensidad y clip. Los cues de actividad/voz se programan por fase
  autorada del clip, con cooldown; no son lip-sync fonético ni un rugido
  disparado por la presencia del jugador. El contacto inferior real
  y la ruptura física son eventos separados. Los sonidos de materia
  procedurales son transitorios originales no musicales; las voces y
  actividades aprobadas se copian byte a byte.
- El oyente consume cada ID una sola vez, independiente de la visibilidad.
  Retardo d/343 segundos (aire de referencia), atenuación por distancia,
  paneo estéreo según el vector derecho y filtro de agudos por distancia
  y rayo de obstrucción contra piezas intactas. La emisión puede preceder
  al audio por varios segundos. No hay HRTF, reverberación de salas,
  Doppler completo, propagación submarina ni repaneado de voz ya iniciada.
  Cola de 64 pendientes, 16 voces existentes, 128 registros; el evento
  se descarta explícitamente si vence el presupuesto, no se duplica.
- Render: hasta ocho emisores independientes por cuadro, preserva los
  canales históricos de nieve y fractura. Costa crea su pipeline de
  partículas en el primer emisor válido y lo conserva al redimensionar.
  La escala de partículas y sus modos polvo/grit, spray balístico, viento
  espiral y expansión de presión se diferencian. Límite de 1000 m para
  los emisores grandes, sin transportar el VFX con el movimiento de cámara.
  Son perfiles procedurales de laboratorio, no simulaciones continuas
  de agua, humo volumétrico ni la apariencia final de Blender.
- El dispositivo real solo abre en sesión interactiva o replay autorizado
  con PLUSD_WORLD_AUDIO_DEVICE. No cambia el volumen del sistema.
  La inspección HOST mezcla 192000 cuadros estéreo a 48 kHz (4 s); solo
  exporta un archivo nuevo si se da PLUSD_WORLD_AUDIO_WAV explícitamente.

## Contactos por hueso en clips largos

En M82, `world_life.effects.activity_marks` permite programar varios apoyos
en una sola vuelta del clip. Si se omite o está vacío, se usa la señal
única de `activity_phase_s`. Los campos originales siguen siendo obligatorios
y se validan al cargar. Para el clip largo se añade un arreglo de marcas
como este.

```json
[
  {"at_s":0.25,"bone":"pie.L","medium":"spray","strength":0.55},
  {"at_s":1.50,"bone":"pie.R","medium":"dust","strength":0.40}
]
```

Cada marca identifica un hueso con envolvente de contacto. El instante
se expresa en segundos del clip, entre 0 y 60, y debe quedar antes del
final al redondear a 120 Hz. Se admiten hasta 64 marcas en orden creciente,
separadas al menos 12 ticks, incluido el paso de la última a la primera.
Los medios permitidos son `dust`, `spray` y `pressure`. La intensidad
admite valores entre 0,05 y 1.

El simulador busca el tick por búsqueda binaria. En ese instante toma el
origen del hueso indicado con `activity_offset`, emite el clip `activity`
y registra la ráfaga con el mismo ID. El autor decide el material y el
instante de apoyo. Las colisiones físicas y la voz conservan su propio
reloj. La escala gráfica de esos apoyos se limita cerca de la cámara
sin afectar a la mezcla espacial. Se conservan los límites de colas,
voces y emisores indicados arriba.

Para verificar, ejecutar `tools/plusd.ps1 -Offline -Backend ash` y comparar
las emisiones de `--inspect-project` con los ticks del primer tramo de
cuatro segundos. Para el cruce frente a cámara usar `-Run -Release` con
el proyecto de prueba y comprobar que la salpicadura deja visible al actor.

## Evidencia

Cuatro laboratorios independientes en el proyecto privado. 13 emisiones,
13 llegadas, cero duplicaciones, descartes o comandos rechazados en el
mezclador HOST. Cuatro PCM no silenciosos, sin clipping. M04 llegó a cinco
emisores simultáneos; las fracturas en ticks 241/242 se escucharon en
400/402 (~1,33 s de propagación a 452 m). El sonido no retrasa la física
ni los efectos visuales.

En prueba de dispositivo real previa al ajuste final del shader,
396 cuadros Vulkan nativo: 12 voces despachadas, 683045 cuadros de señal,
cero errores de stream ni descartes (M01 terminó antes de su pisada del
tick 355). El ajuste final de posiciones y partículas se verificó en
248 cuadros adicionales de Vulkan nativo a 1280x720 con WORLD_VFX_PIPELINE
ready en las cuatro escenas; los WAV finales se mezclaron HOST.
199/199 pruebas ash y 148/148 WGPU, formato, estructura y Clippy limpios.
60/60 fuentes congeladas y 8/8 copias de voces/actividad verificadas;
4/4 copias GLB iguales. VOID WORLD mantiene sus 22 actores, 8 luces y
capa voxel. Sin activar World Life en la partida vigente.

Siguiente 0.5: guardar/restaurar ruinas, estado de criaturas y un marcador
de eventos sin reproducir sonidos antiguos. Luego, partición espacial y
presupuesto de simulación de mapa grande.
