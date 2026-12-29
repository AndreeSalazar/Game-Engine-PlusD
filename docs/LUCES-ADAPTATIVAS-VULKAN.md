# Luces locales adaptativas - Vulkan (carril LUZ06)

Opcional y compatible con las listas antiguas de `sector.scene.lights.json`.
El formato nuevo para importacion de Blender es:

```json
{
  "version": 1,
  "selection": "adaptive",
  "lights": [
    {"position":[-2.0,4.0,10.0],"radius":12.0,"color":[1.0,0.85,0.6],"lumens":800.0,
      "area":{"shape":"rectangle","direction":[0,-1,0],"right":[1,0,0],"size":[3.0,0.35]}},
    {"position":[2.0,3.0,10.0],"radius":8.0,"color":[0.5,0.7,1.0],"lumens":300.0}
  ]
}
```

La lista admite hasta 256 fuentes y un archivo de hasta 256 KiB. Cada fuente
usa coordenadas del runtime, radio 0.15..64 m, RGB lineal 0..1 y flujo 0..50000
lumens; la conversion desde Blender debe declararse en el exportador y no
confundirse con equivalencia fotometrica exacta. Para area, `direction` es la
normal de emision, `right` la tangente unitaria ortogonal, `size` dimensiones
completas 0.01..128 m y `shape`: rectangle, disk o ellipse. Disk exige lados
iguales. El shader recibe normales y semiejes, conservando orientacion y forma.
Un punto no tiene `area`. No se permite `shadow` en el pool adaptive.

## Seleccion y coste

- Seleccion inicial alrededor del actor, luego muestras alrededor del ojo y de
  la direccion de la camara a 5/10 m, incluyendo puntos inferiores. Es una
  aproximacion de influencia, NO un conjunto completo de luces de la escena.
- La contribucion combina flujo, luminancia, radio, atenuacion y emision de
  area unilateral con punto mas cercano y varianza. No conoce normales ni
  oclusion de las superficies receptoras; no tiene rayos ni GI.
- Se recalcula tras 0.8 m o giro aproximado de 11 grados; no por cada cuadro
  inmovil. Los ocho slots maximos favorecen incumbentes un 20%; empates e
  indices son deterministas. Si cambia solo el orden de influencia, no se
  actualizan los slots. No se garantiza transicion imperceptible en cruces.
- Solo al cambiar el conjunto se escriben contador, slots y semiejes en rangos
  existentes del uniform buffer, como comandos transfer/draw sincronizados;
  no se recargan geometria ni pipelines. Se invalida historial de composicion
  para no mezclar iluminacion anterior. No se cambia el presupuesto maximo GPU
  de ocho luces por pixel. El contador y slots no usados se ponen a cero.

## Sombras y oclusion: frontera explicita

La lista antigua (hasta ocho fuentes) permite un unico mapa local de sombras
perspectivo de 1024x1024 para un emisor puntual dirigido indicado por `shadow`,
con proyeccion y geometria rasterizada; el resto usa los proxies de bloqueadores
cuando se activa esa ruta. Las formas de area son unilaterales con una respuesta
aproximada de fuente finita, no sombras blandas trazadas. Las cascadas de sombra
direccional del mundo siguen usando geometria en el modo adaptive, pero **no**
son mapas de sombras de cada foco local. El pool no selecciona/rota una sombra
local sin reconstruir la proyeccion; por eso se rechaza `shadow` expresamente.
El renderer conserva por separado su experimento de BVH software sobre malla
estatica opt-in; no se amplia ni se presenta como colision de luz por foco o
GI global en este carril. Las zonas con oclusion local real indispensable deben
conservar lista fija y emisor dirigido hasta implementar ancla de sombra fija
o multiples mapas de sombras locales. No es paridad con Cycles/Eevee.

## Puertas de salida

- `--inspect-project` muestra `scene.lights` (slots iniciales), `scene.light_pool`
  (fuentes autoradas) y `scene.adaptive_lights`. El contador no demuestra uso
  fisico GPU. Durante gameplay los cambios registran indices del conjunto.
- CPU: pruebas de alcance, reentrada, estabilidad de indices, emision unilateral,
  validacion de formato y limites, paquetes de slots/areas alineados.
- GPU pendiente: prueba en hardware con lista equivalente, pool mayor a ocho,
  desplazamiento y validacion Vulkan; comparar calidad visual, cambios de slots
  y frame time con las mismas sombras. No afirmar FPS/colisiones sin evidencia.
- Consume: datos de emisores; entrega: slots activos y formas de area. Dueños:
  `src/vulkan/coast/local_lights.rs`, Coast y Session; renderer
  `present/area_lights.rs`, `present/passes.rs` y uniformes existentes.

### Evidencia CPU Windows

Estructura y formato correctos; Clippy, 221 pruebas ASH (cuatro nuevas) y
149 WGPU aprobados. Release compilada con `vulkan-preview`. Fixture aislado
con 16 fuentes rectangulares al invocar `--inspect-project` devuelve
`adaptive_lights:true`, `light_pool:16`, `lights:8`, `gpu_measured:false`.
La prueba GPU y su evidencia se conservan en el carril de integracion del
contenido. Logs y fixture local: `No incluye/Adaptive-Lights-01`.