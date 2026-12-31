# Luces agrupadas espacialmente, piloto CPU 0.1 (amarillo GPU)

**Carril:** agrupacion conservadora de emisores de Blender. Consume el pool
validado por `local_lights.rs` (max 256 puntos/areas, sin sombras locales propias).
Entrega listas deterministas de candidatos por celda y un contrato CPU de buffer
para un futuro shader por superficie. Existe para que una zona pueda conocer las
fuentes relevantes sin evaluar las 256 por fragmento. El dueño composicion de
escena es `src/vulkan/coast/local_lights/spatial.rs`, y `inspection.rs` reporta
el piloto; no cambia el backend Vulkan ni el codigo ASTRA.

## Activacion opt-in

En `sector.scene.lights.json`, cambiar solo el selector del objeto de pool:

```json
{"version":1,"selection":"spatial","lights":[
 {"position":[0,3,0],"radius":8,"color":[1,0.8,0.6],"lumens":300}
]}
```

El indice de mundo se construye una vez, en celdas cubicas de 8 metros.
La AABB conservadora de cada fuente incluye su huella orientada (envolvente
rectangular tambien para disco/elipse), radio de influencia y 0.125m de margen
numerico. Para cada muestra del Director se toma la union de IDs relevantes;
la puntuacion, orden estable, histeresis y reserva near/far/reflection quedan
intactas. Las fuentes muy extensas (>4096 celdas) o cuando se supera el maximo
131072 referencias del indice se agregan al fallback global, nunca se eliminan.
Fuentes fuera de la celda consultada no cambian el resultado del selector salvo
contribucion cero. Muestra no finita -> todos los IDs (ruta segura).
`adaptive` original y el formato antiguo de lista conservan su ruta anterior.

**No cambia el render actual:** 8 slots del UBO residente, luces sin sombra
individual, no GI nueva, no mejoras visuales verificadas. El piloto permite
conocer >8 candidatos en una celda; no los ilumina simultaneamente. En modo
`spatial`, `--inspect-project <directorio>` reporta `scene.light_spatial` con
fuentes, celdas/referencias, fallback, y una ventana 8x4x8 centrada en origen de
escena. Describe los bytes de cabeceras + indices de ese paquete hipotetico,
no memoria VRAM. `gpu_clustered:false` y `resident_renderer_limit:8` son explicitos.

## Contrato para el futuro backend ASH (no conectado)

- Coordenadas absolutas coherentes con `position` de luz y `point` de superficie;
  en mundos rebasados convertir ambos al mismo origen antes de computar celda.
  `cell=floor(world_position/8.0)`, **floor** (no truncado para negativos).
- Ventana densa `origin_cell: ivec3`, `dimensions: uvec3`, max 4096 celdas. Lineal
  `id=(z*dim.y+y)*dim.x+x` tras restar origen y comprobar limites.
- Cabeceras `std430 uvec2[offset,count]` (stride 8 bytes) y SSBO de `uint` IDs
  (stride 4 bytes). `offset` es un indice, no byte. IDs ascendentes unicos;
  cada celda incluye fallback global completo y todas sus fuentes locales.
  Max 65536 referencias. Rango de cabecera e ID se comprueba antes de leer.
- SSBO inmutable de 256 registros maximo, cada uno cuatro `vec4` (64 bytes):
  `position_radius`, `color_lumens`, `area_direction_half_width_signed`,
  `area_right_half_height`; heredar exactamente `packet`/`shape` existentes.
  El signo negativo identifica disco/elipse; dos ceros marcan puntual.
- Fuera de ventana o overflow: no truncar silenciosamente; conservar ruta
  Director anterior en el shader y marcar estado diagnostico. El constructor
  CPU de paquete devuelve None en overflow, nunca un prefijo parcialmente valido.
  Antes de despliegue se debe decidir ventana/reactualizacion segun camara y
  teletransportes; conservar SSBO y descriptores hasta completar fence.
- Primera integracion GPU opt-in: usar lista por superficie en los pases de
  iluminacion directa, compartir calculo de material/sombra existente y medir
  reflejos/planar por separado. No sumar UBO + SSBO para una fuente duplicada.
  Mantener ruta legacy, producir capturas comparables con >8 fuentes que afectan
  regiones distintas, validar shader SPIR-V y sincronizacion/descriptores.
  Comparar GPU ms P50/P95 y calidad A/B con misma escena/perfil/camara.

## Validacion CPU

8 pruebas del carril: director anterior, huella, rechazo de datos, reflejos,
prueba diferencial con 48 fuentes y 20 posiciones de camara, barrido aleatorio
no (rejilla determinista 96x80x3 = 23040 puntos), incluidas coordenadas negativas,
y paquete denso conservando 20 IDs simultaneos en celda. Desbordamiento y
fallback global 256 fuentes verificados. No prueba ventana ni GPU.


## Fase 0.2: iluminacion directa agrupada, implementacion ASH (amarillo GPU)

Laboratorio aislado sobre el piloto anterior. Arranque opt-in doble:
`selection: "spatial"` y `PLUSD_CLUSTERED_LIGHTS=1`. Sin ambas condiciones
las ocho luces residentes mantienen el calculo de material habitual. El
`--inspect-project` sigue siendo CPU, no ejecuta la nueva ruta de shader.

La primera implementacion GPU usa **mascara de bits compacta** en vez de las
listas variables propuestas arriba: 256 celdas de ventana fija 8x4x8, 8 `uint`
por celda (256 fuentes posibles), una fuente se representa una sola vez.
La ventana en metros mide 64x32x64 alrededor del origen de escena, no sigue
la camara. Fuera de esa ventana, o ante cabecera deshabilitada/invalidada,
se utiliza el Director original de ocho luces. Una diferencia de iluminacion
al cruzar el borde sigue siendo posible; desplazamiento de ventana/transicion
queda para una fase posterior. Los emisores se conservan inmóviles (pool de
escena, no luces dinámicas del gameplay).

ABI concreto, `std430 readonly uint words[]`, binding 12 exclusivamente en
layout de terreno con paleta + scene uniform, no composición/glass. Offset
16640 B del buffer anterior y rango SSBO 24608 B, el UBO de 16384 B y sus 256 B
de shape mantienen exactamente el rango/offset previos. Total buffer 41248 B
(incremento fijo 24608 B por terreno, incluso cuando deshabilitado para mantener
layout válido; cabecera cero en legado). Inicialización y subida <=65536 B
incluida la ruta local de memoria. Barrera transfer-write -> fragment
shader-storage-read bajo fence existente; no descriptor dinámico ni puntero
reciclado en vuelo. El paquete se sube una vez al instalar escena, al cambiar
las ocho luces de respaldo no se reescribe. El rango de 16640 está alineado a
256 B; se conserva el uso UNIFORM y se añade STORAGE al buffer propietario.

| Palabras u32 | Dato |
| --- | --- |
| 0 | `0x504c4301` para habilitar |
| 1 | count real 1..256 |
| 2..4 | origen de ventana (celda i32) |
| 5..7 | reservado cero |
| 8..4103 | 256 registros × 16 palabras: 4 vec4 posición/radio, color/lumen, normal/half width, right/half height |
| 4104..6151 | 256 celdas × ocho palabras: bit ID por luz, eje x rápido, y, z |

No hay truncamiento: cada bit se recorre una vez con `findLSB` y `bits &=
bits-1`; fuera de la ventana o disabled sólo el banco UBO, nunca ambos. La
geometría de área, Lambert, BRDF y proxy de oclusión de bloqueadores usan el
mismo cálculo que el renderer existente. Sombras de foco no están admitidas
por pool agrupado; si aparecen, el shader elige ruta anterior. El piloto
alcanza **iluminación directa por superficie** de terreno/atlas y el pase
planar que compila ese mismo shader, no convierte niebla, lluvia, glints de
agua/humedad, trazado RT indirecto, glass, snow-vertex o RVS compute en
agrupados. Esas rutas especializadas retienen ocho luces. No cambia GI ni
promete sombras reales de 256 luces. No añadir emisión global duplicada.

Validación CPU: 219 pruebas de la app Vulkan, 96 backend aprobadas (una prueba
microbenchmark ignorada preexistente), Clippy `-D warnings`; paquete con 33
fuentes verifica cruce bit 31/32 y rechazo de bit fuera de count. CPU prueba
máscara de 20 luces simultáneas. 10 variantes únicas de shader con binding12
validadas `spirv-val --target-env vulkan1.4`: planar, terrain, terrain-filter,
terrain-cine-path, terrain-path-filter, terrain-ray-filter, terrain-rvs-live,
terrain-software-ray, world-atlas, world-atlas-filter. Semáforo CPU/compilación
verde, GPU amarillo. Prueba pendiente RTX: A/B misma escena/cámara y exposición,
validación Vulkan con GPU activa, una celda con >8 emisores (medir presencia de
luz en superficies separadas, no sumar al UBO), teletransporte fuera de ventana,
comparar ruta deshabilitada con baseline, tiempos GPU p50/p95. No se afirma
resultado visual ni rendimiento hasta esa prueba.


### Evidencia física RTX 3060 (fase 0.2, directo/raster)

Build Release del commit a060040, `cargo build --locked --offline -j 2
--release --no-default-features --features vulkan-preview --bin plusd-vulkan`;
SHA256 binario DAD61FC91B8F7A4DEF42E2D128E3F36C92E61D461F0744641E612D2B76252398.
GPU NVIDIA GeForce RTX 3060, Vulkan 1.4.341, 640x360 B8G8R8A8_SRGB;
`PLUSD_VK_VALIDATION=1`, `PLUSD_VK_FRAMES=12`, `PLUSD_VK_ENCUENTRO=1`,
`PLUSD_VK_ENTRADA_FIJA=1`, captura PNG y selector `PLUSD_CLUSTERED_LIGHTS=0/1`.
Iluminación direccional/ambiente cero, cámara autorada inmóvil, placa mate gris,
ocho fuentes de color cálido y cuatro fuentes azules extra. Geometría y
exposición constantes entre pares. Los tres fixtures fueron admitidos por
inspector CPU: Inside8 max 8/celda, Inside12 max 12/celda (8 celdas >8),
Outside12 trasladado a X48 fuera de ventana, max0 dentro. El Director admitió
8/12 fuentes cálidas fuera de ventana al actualizar cámara.

| Comparación real | Píxeles distintos | Resultado |
| --- | ---: | --- |
| Inside8 off vs off repetición | 0 | PNG SHA idéntico |
| Inside8 off vs on | 0 | Sin duplicación de fuentes |
| Inside8 off vs Inside12 off | 0 | Legacy excluye 4 fuentes extra |
| Inside12 off vs on | 32,485 | Aporte azul de 4 fuentes adicionales |
| Outside12 off vs on | 0 | Fallback, ambos con 8 IDs iguales |

Inside12: ROI central (224,115)-(416,244) media RGB8 148.18/136.05/106.83
->149.61/142.58/136.33; azul +29.50/255, delta máximo 37 en toda la imagen.
22,506 píxeles ROI modificados. Es una imagen de placa real iluminada, no
un test negro ni cambio de cámara. Hay 7 logs con 12 frames presentados,
0 mensajes `Validation Error`, VUID, device lost o VK_ERROR. No se midió
rendimiento por carriles concurrentes. Evidencia local: `No incluye/Clustered-Lights-02`
(fixture, generador, script, inspecciones, logs, PNGs y `Captures/Analysis.json`).
El semáforo físico del fixture directo/raster es verde; contenido real, movimiento
entre ventanas, costes GPU y demás pases especializados quedan amarillos.
