# Infectados: banco de modelos VZR1 v0.1

El encuentro nativo existente permite una malla principal ASH1 y cuatro clips
VZR1 (marcha/ataque/reaccion/caida). La variante `outbreak.variants` esta
orientada a diversidad de autor, no altera velocidad, dano, vida, AI, musica
ni reglas de combate. El formato anterior con una malla y animacion opcional
sigue funcionando. `variants` requiere que el principal y los adicionales esten
rigged. Maximo cuatro modelos totales, archivos independientes por malla.

## Contrato de escena

Se puede ensayar en una copia privada de proyecto plano transitable (pies de
infectado actuales en y=0), sin activar prologo ni vida fisica adicional:

```json
"outbreak": {
  "mesh": "Runner-A.ashmesh",
  "animation": "Runner-A.locomocion",
  "variants": [
    {"mesh":"Runner-B.ashmesh","animation":"Runner-B.locomocion"},
    {"mesh":"Runner-C.ashmesh","animation":"Runner-C.locomocion"}
  ],
  "waves": [[[0,-2,1],[2,-2,1],[-2,-2,1]]],
  "exit": [4,-4]
}
```

Las posiciones son solo ejemplo para un plano de laboratorio, deben adaptarse
al mapa y no ocupar obstaculos. Se exige world_walk, movimiento del actor y
posiciones de spawn/exit accesibles. No incluir `front`, `pickup`, `ragdoll`
ni `world_life` si se desea una prueba independiente del prologo y de los
experimentos fisicos. Ragdoll compartido no se admite con variantes (los perfiles
dependen de correspondencia de articulaciones); animacion de caida funciona.
Las rutas de la lista multi-rig son relativas al directorio de la escena, sin
traversals ni referencias externas/simbolicas que escapen la carpeta. Una malla
o un rig repetidos se rechazan en la lista. ID de modelo conserva asignacion
`(oleada_indice + spawn_indice) % numero_de_modelos`, incluida la caida, por lo
que eliminar un infectado no recolorea o cambia los supervivientes.

La horda sigue siendo un batch residente unico, reconstruido por la via previa
al ritmo de simulacion. Rigs cachean poses CPU por modelo, no uno por enemigo.
Se reservan slots horda=258 y frente=259 (capas estaticas 0..255, pasto y
palmeras 256/257); asi no se pisan las capas de contenido grandes. El carril
world_life conserva sus slots experimentales antiguos, no combinarlo con mapas
con muchas capas sin verificar/reservar esas ranuras en otro cambio.

## Presupuesto y verificacion CPU independiente

Por modelo ASH1: archivo <=1MB, max 12000 vertices/36000 indices y datos
finitos/rango previo, sin atlas ASH2. VZR1: archivo <=4MB, max 256 huesos,
2..64 muestras por clip, exactamente 4 clips, pesos suman 65535, matrices y
poses verificadas. Para el banco el limite de payload persistente CPU (mallas,
pesos y poses predecodificadas) es 96 MiB, comprobado antes de reservar la tabla
completa de poses. No incluye estructuras auxiliares/transitorias, pila o RAM
ocupada por el escenario. El presupuesto maximo de lote de una oleada es 96k
vertices y 288k indices, aun contando caidos (no exceden la poblacion original).
La estimacion GPU de geometria es 68 bytes/vertice empaquetado + 4 bytes/indice;
se informa tambien doble lote porque la sustitucion puede coexistir con el
anterior. No es un medidor real de VRAM; no incluye estructuras/sombras/escena.

```
plusd-vulkan.exe --inspect-infected Native Runner-A.ashmesh Runner-A.locomocion Runner-B.ashmesh Runner-B.locomocion Runner-C.ashmesh Runner-C.locomocion
```

Sin ventana/driver, decodifica cada par con el contrato exacto y devuelve
model_count, vertices, triangles, bones, frames_per_clip, clips=4, bytes CPU y
estimaciones de lote conservadoras (hasta 8 del modelo mayor), gpu_measured=false.
No prueba representacion ni gameplay. `--inspect-project` incluye
`scene.infected_models`, que usa la asignacion real de cada oleada y presenta
sus indices de modelo, y devuelve el perfil de frente por separado. Las pruebas
reales de GPU deben correr el encuentro actualizado a partir de otro proyecto
QA, comparar aspecto/movimiento/caida y ausencia de VUID.

## Carril VZ-MODELOS-01

- Consume modelos ASH1+VZR1 y oleadas; entrega banco de modelos aceptados con
  presupuesto y seleccion de spawn estable. Dueños: `outbreak/models.rs`,
  `outbreak/rig.rs`, `outbreak.rs`, `coast/inspection.rs` y CLI Vulkan.
- Pruebas CPU: decodificador, presupuesto, rutas y asignacion/caida. La
  animacion de piel mantiene algoritmo y los tests previos de combate/ragdoll.
- GPU/ventana y resultado artistico pendientes del carril de contenido.

### Evidencia CPU Windows

StructureOnly, formato y Clippy correctos. 226 pruebas ASH y 149 WGPU
aprobadas; Release compilada. Fixture independiente de tres pares ASH1/VZR1
con 52 huesos, cuatro clips y 25 muestras por clip admitido; inspeccion de
proyecto devuelve oleadas [[0,1,2],[1,2,0]]. El CLI rechaza una malla repetida
y traversal con exit 1. Se admitio tambien un banco autorado de tres modelos
con 63,943,096 bytes persistentes CPU de un limite de 100,663,296; el reporte
estima 5,247,488 bytes de geometria GPU para el lote conservador mayor, pero
no demuestra consumo GPU ni que el encuentro completo se haya ejecutado.
Evidencia local separada bajo No incluye/Infected-Models-01; no se incluyen
assets privados ni resultados de arte en el repositorio del motor.
## Guardia semantica de matrices humanas `human_v1`

Una tabla VZR1 numericamente finita puede llevar escalas de escena no canceladas
al exportar desde Blender y colapsar un cuerpo. El banco opt-in de multiples
modelos y el CLI `--inspect-infected` (incluso con un solo par) exigen que en
los cuatro clips y todas las muestras, las tres columnas lineales de cada
hueso con algun peso de piel no nulo tengan norma entre 0.5 y 2.0. Exigen
ademas volumen absoluto normalizado de la base >=0.1 para rechazar ejes casi
colineales, sin imponer ortogonalidad exacta ni prohibir escalas artisticas
moderadas. Se comprueba antes de reservar toda la tabla de poses. El error
registra clip/muestra/hueso y normas/volumen; `weighted_palette` del reporte
informa rango medido, huesos ponderados y volumen minimo. Controles sin pesos
no participan. Los encuentros legados de un unico modelo y el ragdoll antiguo
conservan admision previa, sin guardia estricta (campo null).

Esta es una barrera contra errores graves de unidades o degeneracion, no valida
el gesto artistico ni equivale a comparar cada vertice con Blender. La prueba
regresiva demuestra que un VZR1 con escala 0.218 era finito y admisible en el
lector legado, ahora es rechazado por la guardia; un rig unitario se acepta y
un control no ponderado no causa falso rechazo. El exportador debe conservar
ademas su prueba independiente de posiciones deformadas en las cuatro pistas.
### Comprobacion del guardia CPU

12 pruebas del carril outbreak aprobadas, incluidas la regresion 0.218,
la compatibilidad con lectura legada y pesos nulos; Clippy del bin Vulkan
correcto. Inspector debug: tres rigs con escala de unidad erronea 0.218
rechazados individualmente con exit 1 en clip 0/frame 0/hueso 0. Los tres
rigs reexportados y dos originales unitarios aprobados; normas ponderadas
reexportadas entre 0.999975 y 1.000007, volumen minimo >0.999999. Esta
comprobacion no mide render ni compara posiciones con el autor. Evidencia
local ScaleGuard; el Release global requiere integrar los carriles en paralelo.