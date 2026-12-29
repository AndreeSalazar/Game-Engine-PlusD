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
experimentos fisicos. No se comparte ragdoll entre variantes: cada perfil corresponde a su propio rig.
Si no se declara perfil, funciona la animacion de caida.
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
## Especialistas de juego por modelo (opt-in)

`outbreak.behavior` configura el modelo principal; cada objeto en `variants`
puede declarar su propio `behavior`. Ejemplo (archivos ilustrativos):

```json
"behavior": {"move_speed":1.0,"attack_reach":1.0,"attack_rate":1.05},
"variants": [
  {"mesh":"Heavy.ashmesh","animation":"Heavy.locomocion",
   "behavior":{"move_speed":0.62,"attack_reach":1.35,"attack_rate":0.72,"health":8}},
  {"mesh":"Agile.ashmesh","animation":"Agile.locomocion",
   "behavior":{"move_speed":1.28,"attack_reach":0.9,"attack_rate":1.22}}
]
```

Todos los campos son opcionales. `move_speed` (0.45..1.65) multiplica la
velocidad anterior por oleada/posicion; `attack_reach` (0.75..1.6) multiplica
el alcance anterior de 0.95 * tamano; `attack_rate` (0.6..1.5) multiplica el
avance del reloj de la animacion/ventana de ataque. La ventana nominal del
primer golpe sigue en 0.44 de los 0.94 segundos del reloj, no es una nueva
tecnica de combate. El cooldown compartido del jugador, dano, reaccion a herida,
trayectos, colisiones y linea de vista siguen las reglas previas. `health`
(1..30) es un entero absoluto de vida opcional; si se omite, conserva 3 o 17
segun el tamano. El perfil requiere un rig (no promete cadencia en movimiento
procedural sin clips). Los campos/valores desconocidos se rechazan.

El perfil queda copiado junto al ID determinista del modelo en cada spawn y
se conserva al caer y entre actualizaciones. Se vuelve a cargar al reiniciar
la oleada/encuentro, sin azar. El movimiento irregular artistico depende de los
clips autorados; estos multiplicadores no crean IA nueva ni zigzags.
`scene.infected_models.models[].behavior` muestra valores efectivos al inspeccionar
proyecto. El inspector de archivos independiente informa los valores por defecto,
porque no consume la receta de oleadas.

### Prueba determinista CPU a 15 Hz

- Una unidad con velocidad 0.62 recorre 0.682 m en 1 s y otra 1.28 recorre
  1.408 m, con mismo slot/oleada/tamano. A distancia 1.15 m, alcance 1.35 inicia
  ataque, mientras alcance 0.9 se aproxima. Pared interpuesta impide ataque.
- Primer golpe aislado con rate 0.72: 10 ticks (0.667 s), rate 1.0: 7 ticks
  (0.467 s), rate 1.22: 6 ticks (0.4 s); aplica el mismo dano configurado.
- Salud explicita 8 y anterior 3 comprobadas; perfil permanece en cadaver y
  modelo restante sin depender de su nueva posicion en el array.
- 15 pruebas focalizadas outbreak aprobadas. Render/UI y medicion GPU pendientes
  del carril de contenido. Evidencia local Infected-Models-01/Specialists.
Clippy del bin Vulkan aprobado y compilacion debug correcta. Inspeccion de
proyecto con tres perfiles devuelve los coeficientes declarados, rechaza
velocidad 0 con exit 1 y conserva 1/1/1 y salud null en los tres modelos de
la receta original sin perfiles. Release global no recompilado durante los
carriles concurrentes del renderer.
## Caida fisica propia por modelo (opt-in)

El `outbreak.ragdoll` pertenece solamente al modelo principal; cada elemento
`outbreak.variants[]` puede incluir su propio `ragdoll`. Si falta, sigue usando
el cuarto clip VZR1 de caida sin simulacion fisica. Ejemplo didactico de dos
huesos (cada rig real necesita su numero exacto de segmentos):

```json
{"anchors":[[0,[0,1,0],0.1],[1,[0,1.5,0],0.1]],
 "links":[[0,1]],"segments":[[0,1],[0,1]],"impulse_scale":0.65}
```

Cada ancla contiene indice de hueso, centro bind en unidades de la malla Y arriba,
y radio. De 2 a 64 anclas, 1 a 256 enlaces, un segmento por hueso. Los perfiles
son validados con su VZR1 y no se heredan. Con varios modelos, se mantiene la
comprobacion de matrices ponderadas y se rechazan enlaces/segmentos degenerados
(con longitud local fuera de 0.002..8) en cada muestra de los cuatro clips. Al
iniciar se comprueba tambien la pose interpolada; si falla se conserva el clip
normal. El cuerpo conserva pose viva (incluida reaccion previa en modo multi),
y se deforma con las articulaciones propias de su modelo. El viejo encuentro
de un solo modelo conserva el comportamiento previo al omitir los campos nuevos.

`impulse_scale` es multiplicador opt-in 0.5..1.5 de velocidad inicial de cada
nodo; 1.0 por defecto, no representa masa real ni altera dano o IA. La gravedad,
masas iguales, arrastre y solver existentes quedan intactos. La simulacion usa
cuatro subpasos 60 Hz por tick de juego 15 Hz, hasta 1.65 s, plano de suelo y
columnas verticales preexistentes. No es ragdoll general de edificios, ni tiene
colision entre cadaveres, restricciones angulares completas o rotura de tejidos.
Hasta ocho cuerpos dentro de la oleada, 512 nodos y 2048 enlaces como cotas
conservadoras; se elimina el anterior lote al avanzar de oleada. Memoria de
perfiles y anclas de poses contabilizada junto a los modelos existentes.

`--inspect-project <directorio>` expone en `scene.infected_models.models[]`
el resumen `ragdoll` (null si no tiene perfil), y `ragdoll.cpu_probe.runs`:
dos pruebas aisladas de impulso en X/Z, con pose fija mezclada, suelo y columna.
Muestra 0..1.5s cada .25s del centroide, finitud, minimo margen al suelo y
maxima penetracion de pared (despues del primer paso). Esto no ejecuta combate
ni render, no es medicion GPU y no demuestra colisiones en la escena real.

Pruebas enfocadas: guardia 0.218 activa con perfil ragdoll, rechazo de anclas
coincidentes, impulso 0.5 vs 1.5 sobre dos nodos (distancia distinta), suelo,
columna, finitud y deformacion. El resultado de contenido y capturas corresponde
al carril de juego.
