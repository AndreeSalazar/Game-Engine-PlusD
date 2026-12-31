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
