# Escalas-Píxeles 0.1 — Director de resolución perceptual
01/01/2027, Eddi Andreé Salazar Matos. Extiende RVS-SCALE-01.
Política regional Rust y referencias CPU, **no** selección 240p en GPU en
tiempo real todavía. El laboratorio de resolución global es un control.

## Reglas
- Salida nativa del monitor separada de las muestras del render; las zonas
  importantes conservan mayor calidad, no todo se reduce.
- 1080p→900p (5/6), 810p (3/4) y 720p (2/3) son opciones globales de QA
  Ultra. 480p y 240p son niveles regionales potenciales, jamás presets
  globales de este piloto.
- Niveles admitidos por huella visible, movimiento, contraste, error
  proyectado y medición respecto a una referencia nativa vigente.
  Distancia física sola no sirve: silueta de un titán puede ocupar pantalla.
- Prioridades críticas, transparencias/emisores, bordes de profundidad,
  disocclusion, guías inválidas/obsoletas y error >2 RGB8 → nativo.
  Recuperar inmediatamente; sólo reducir tras ocho cuadros estables.
- Umbrales de arranque en plusd-rvs/pixel_scales.rs, no certificado
  comercial. CPU dirige políticas y prepara referencias, GPU dibuja
  y reconstruye; no descargar framebuffer por tesela cada cuadro.
- 4K/8K se dibujan nativos como referencia fija del laboratorio, no para
  juego a 8K. Downsample lineal, con antialias por promediado de área.
  Una referencia de imagen fija no prueba identidad geométrica ni
  temporal, y una baja resolución sintética no equivale a render real.
- Supersampling selectivo futuro: mantener o aumentar muestras en
  bordes reales, señales finas, Rei, HUD y disocclusions; probar giro y
  objetos finos antes de promover. Usar regiones de compositor existentes,
  evitar otro motor y medir coste de todo el frame, no sólo del shader.
- RT y escala: declarar desde Coast si hay capas elegibles para solicitar
  BVH más adelante. Si no hay QA explícita, la ruta vuelve a resolución
  nativa antes de alocar. Un consumidor directo que intente instalar
  rayos después de elegir una ruta rastrada no autorizada recibe error.
  PLUSD_RVS_RT_SCALE_QA=1 sólo permite el piloto RT con los controles
  acotados anteriores. No es Path Tracing ni certificación en campaña.

## 720/810/900 Ultra real
RTX3060, copia MERIDIAN L22, 1080p salida, preset ultra High y planar
reflections, raster, sin límite, 361 frames por corrida. Últimos cuatro
bloques GPU; tiempo total incluye prepare/sun/planar/scene/compose/upscale/history.
Release SHA 7BF58EE741DBBEB45F205FB3383FD324454EA641843BBBAF1FD9D5C3249030D4.
| Caso | GPU total ms | Compose ms | Upscale ms | FPS perfil | p95 ms | p99 ms |
|---|---:|---:|---:|---:|---:|---:|
| 900 A1 |9.34656|3.90330|.18920|85.98|15.286|16.356|
| 720 B1 |6.99538|2.69095|.18757|101.28|15.509|16.078|
| 810 C1 |7.99317|3.22607|.18095|95.36|14.908|16.042|
| 810 C2 |8.03177|3.25483|.17683|95.33|14.926|15.420|
| 720 B2 |6.97410|2.70718|.17542|101.89|15.305|15.906|
| 900 A2 |9.60812|4.03520|.21063|85.31|14.999|15.770|
GPU media 900/810/720 =9.47734/8.01247/6.98474 ms.
FPS media 85.645/95.345/101.585; 720 vs 900 +18,61%.
P95 no mejora repetiblemente a 720: prep CPU p95 7–9,5ms según corrida;
no concluir saturación de CPU total, se mide un tramo crítico.
Native/900/810/720 M81 120 frames cada uno, validation Vulkan, captura
fija. 720 vs native: 90,9775% dentro de 2 RGB8, MAE1.57301, max242.
810 91,9492%, MAE1.388607; 900 92,2081%, MAE1.337569.
No certificación visual de regiones críticas ni temporal.
Pico asignación Vulkan (bytes): Native 290846728; 900 265123848;
810 245135368; 720 226457608. Reducción local heap0 respecto native
24,53 / 43,59 / 61,41 MiB; los otros heaps iguales. Cero pendientes
en trazas, no memoria física residente. 2166 profile +480 validation.

## RT software real
Fixture propio RTLODWorld solid, 1 capa elegible, 1208 triángulos raster,
BVH simplificado 68 triángulos, 49 nodos, 7436 B. Primer intento detectó
que el BVH se instalaba después de alocar frame scale (fallback incorrecto).
Corregido en configuración anticipada de Coast y defensa del backend;
3 nuevos casos 61 frames con validación, mismo fixed input:
- RT2-Native base 8.2343 ms, sin upscale.
- RT2-Fallback (petición 5/6 sin QA RT): native, base 8.2500 ms; mismo PNG
  SHA 1441D8DFFAC0FDC7134DA3AF16766ACE9B59AC5C4FBBFB79B1887F8188833332.
- RT2-900 (QA explícita): 1600x900→1920x1080, 61 reconstrucciones,
  base 5.5805 ms + upscale .1426 ms, BVH igual, sin VUID/SYNC/Validation
  Error observado. Una medición corta, no A/B/B/A ni promoción default.
Release corregido SHA F3AD1BC62573BA72FE72327C23B7ED7D42AFF6E623535D9914B43991C911C665.

## Supersampling de referencia CPU
tools/validation/pixel_scale_reference.py usa NumPy/Pillow en CPU.
Archivo A4K.png anterior y nuevo Master8K.png (7680x4320 real, 120
cuadros, Vulkan validation sin error observado). 8K base 80.9538 ms,
wall 5,69 FPS; pico asignado 2131159048 B (2032,43 MiB), 0 pendientes.
Referencia downsample lineal 4x4 para salida 1080p, mapa 2040 teselas 32x32:
| Nivel potencial | 4K tiles | 8K tiles | 8K píxeles |
|---|---:|---:|---:|
| Nativo/protegido por color |1187|1164|1191168|
| 900 |71|66|67328|
| 720 |89|104|106496|
| 480 |398|399|399872|
| 240 |295|307|308736|
8K potencial 240:14,89%, 480:19,28% de píxeles salida. 4K 14,32%
y19,22%. Este es análisis offline de color y error sintético, no GPU viva
ni prueba de estabilidad geométrica; el siguiente filtro debe proteger
cámara, actor, letra y siluetas incluso si el color interior es uniforme.
La referencia 8K vs 1080 nativo difiere (MAE1,2301 RGB8); no llamar
al 8K una verdad física. Quality compare en Reference4K/Reference8K.

## Decisión CPU: 1/2/4/6/12 trabajadores persistentes
Ejemplo Rust pixel_scales_bench; distribución de teselas derivada del
mapa 4K y guías sintéticas, no lectura GPU ni reconstrucción de imagen.
2 rondas, 240 muestras (tras calentamiento), Ryzen 5600X, trabajadores
lógicos sin afinidad, coste incluye barreras de despertar/fin. Todos
los checksums exactos entre cantidades de trabajadores.
| Teselas | 1 hilo p95 µs | 2 | 4 | 6 | 12 |
|---|---:|---:|---:|---:|---:|
| 2040 |11,2–11,3|19,5–24,9|18,5–25,1|47,3–53,8|163,2–173,0|
| 8160 |47,8–50,8|35,2–41,2|32,5–38,7|14,4–63,7|157,2–165,3|
| 32400 |190,0–203,7|114,4–115,2|76,9–97,7|106,5–114,9|185,5–188,0|
| 129600 |747,0–1003,1|413,2–414,9|292,8–341,6|259,6–363,5|323,9–388,0|
Recomendación inicial: un hilo en 2.040, 4 para 8.160/32.400 y 4–6
sólo con evidencia a partir de 129.600; no fijar todos a 12 ni afirmar
que el p95 de juego baja por un kernel sin adquisición de guías.
Preparación de referencias y decisiones complementan GPU; no readback
sincronizante por píxel. Actualizar con costes medidos y presupuesto
MASTER; una escalada de calidad no espera histéresis.
21 tests RVS, 105 Vulkan, Clippy app/RVS/example y Release correctos.
Evidencia privada No incluye/PIXEL-SCALES-20270101-121700.
Siguiente: clasificar guías actuales y proteger durante giro y
disocclusion; probar un efecto regional real con costo neto y A/B/B/A.
No afirmar 480/240 en tiempo real por el mapa. Mantener 30/60 al final.
## Estructura
Resize separado del coordinador (present.rs 935 líneas) y constructor de escala
movido a palette.rs (pipeline/mod.rs 985). 105 tests backend, Clippy preview y
check sin preview correcto (dos avisos previos de budget), sin cambio funcional.
