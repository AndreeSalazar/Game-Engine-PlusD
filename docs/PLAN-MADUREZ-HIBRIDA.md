# Plan de madurez hibrida PlusD - 30 diciembre 2026

**Autor y direccion:** Eddi Andree Salazar Matos. PlusD / VOID WORLD.
**Objetivo:** una vertical slice jugable y emocional, no un benchmark de
reflejos. Blender dirige arte; PlusD ejecuta mundo, eventos, animacion,
sonido y render. Raster cinematografico es la base; software RT
selectivo debe aportar calidad visible y tener coste limitado.
La inspiracion en Mass Effect Legendary Edition es de direccion visual
(equipamiento creible, luz localizada, contraste y narrativa), no de
copia de assets, codigo ni afirmacion sobre su algoritmo interno.

## H0 - Base y autoridad

Master f047f6c conserva 48 hitos de laboratorio integrados como candidatos.
Se conserva el control anterior y la comparacion local C03 a 720p.
Estado: verde local de integracion; CINE global no aprobado.
SUPER GRAFO es auditor externo al runtime: grafo de impacto, Git,
contratos Vulkan, GLSL y verificaciones; no sustituye al compilador,
validacion ni benchmarks. Sus enlaces potenciales no son garantias.

## Examen por etapas (avance incremental, sin promocion silenciosa)

| Etapa | Contrato y motivo | Examen de salida |
|---|---|---|
| H1 Raster como base | PBR, sombras, sondas y materiales con luz ubicada; perfiles explicitos e independientes de resolucion. | C01/C02: carta visual material por material y escenas S17/Aurora/Q-17; negro y reflejo no confunden materiales. |
| H2 RT selectivo | El SW BVH existente sirve solo a superficies elegibles; fallback raster conserva iluminacion. CINE autorado sigue opt-in. | C02/C03: paridad ruta anterior vs selector nuevo; diferencias raster vs RT justificadas. C06: coste por escena y p95/p99, no declarar PT completo. |
| H3 Temporal | Identidad de cuadro, invalidacion por cambios de luz/camara, lluvia, vidrio y fractura. | C03: A/A y A/B 1080p, recorrido dinamico, sin ghosting indebido ni geometria perdida. |
| H4 LV/GPU/CPU | CPU prepara contratos, GPU genera listas; preservar luces/reflejos fuera de vista; reutilizar buffers cuando identidad y vida lo permiten. | C02/C03/C06-U: cuatro bancos, control A/A, 3x3600 muestras, perfil separado. No usar reduccion de draw calls como FPS. |
| H5 Residencia y SSD | Prefetch, recursos criticos, retiros por valla, presupuesto real y sin duplicados innecesarios. | C07-L: TTI y franja de transicion, tres repeticiones frio/caliente, RAM/VRAM/SSD; TP no pierde mundo ni input. |
| H6 Cadencia y portabilidad | Render 1080p/60 estandar en RTX3060 como objetivo; 720p/30 raster GT1030 2GB como hipotesis; perfiles Ultra optativos. | C06-S: 10 min con p95/p99 y 0 fuera del presupuesto objetivo; C08/C09: resize, minimizar, control, hardware fisico AMD/gama baja. No anunciar requisitos no probados. |
| H7 Experiencia y Steam | Demo coherente Rei/Aurora/AXIOM/puerto y zona hostil, dialogo, control tercera persona, sonido espacial, accesibilidad, sin DRM previsto. | Prueba humana completa, errores/guardado/recuperacion, empaquetado privado separado de motor publico y examen C10. |

Estados iniciales: H1/H2 amarillo (rutas existentes y selector nuevo);
H3/H4 amarillo (pruebas locales); H5-H7 pendientes. No es fecha de
publicacion, ni certificacion comercial. Cada etapa deja contrato,
prueba negativa, evidencia, rollback y alcance real. Se aplica por
orden de dependencia, conservando los experimentos rechazados.

## H1/H2.01: seleccionar transporte de mundo

Consume graphics.world_lighting en Project.json y --world-lighting
de la CLI; entrega un enum resuelto al cargar Coast; evita consultar
variables por capa. Campos explicitos del manifiesto y CLI prevalecen
sobre presets; la variable diagnostica existente PLUSD_LIGHTING se
resuelve una vez al inicio (software o selective = mismo SW BVH).
Todos los presets y proyectos sin campo conservan raster por defecto.
Classic conserva el control historico. No se agrega un nuevo shader ni
se cambia el presupuesto actual. CINE_EMISSION/INDIRECT siguen
experimentos de diagnostico separados y no se activan implicitamente.
La calidad de superficie y los reflejos planares se regulan aparte.

Duenos: src/vulkan/graphics.rs (contrato), project.rs (resolucion),
coast/mod.rs (consumidor); GPU conserva present/world_light.rs y
shaders/scene/software-ray.glsl. Salida: Rust, Clippy, estructura,
prueba fisica del selector y comparacion visual/reporte. El modo
selectivo no implica cobertura de cada evento, espejo o personaje.

### Resultado H1/H2.01: verde local del contrato, amarillo global de calidad

- Estructura, formato, Clippy -D warnings y Release aprobados. 165/165
  tests de aplicacion (2 nuevos). Backend no modificado en este hito.
- SUPER GRAFO impacto: 1 consumidor directo (src/bin/plusd-vulkan.rs),
  0 indirectos conocidos; la consulta es lexica, incluye revision manual
  del consumidor Coast y pruebas de manifest/CLI. No implica cobertura total.
- RTX 3060, QA-Encuentro-02, 720p, 24 cuadros, entrada fija, replay y
  validacion: raster predeterminado y explicito PNG identicos; software
  diagnostico y selective CLI PNG identicos, respectivamente. Repeticion
  con build final, los dos hashes respectivos iguales, cero VUID y
  errores de validacion observados. Entre modos hay diferencia real de
  imagen, no se exige equivalencia entre calidades distintas.
- Inspector sin GPU: standard = 0 capas elegibles; high = 1. En standard
  el atlas PBR se sustituye por color de vertice, por lo que solicitar
  selective no implica BVH activo. El primer piloto standard fue
  **invalido para medir coste RT**; se detuvo al verificar que no habia
  BVH. No se cambia silenciosamente la calidad elegida por el usuario.
- Piloto PBR high, 1920x1080, A/B/B/A, IMMEDIATE, 120 cuadros calientes
  + 240 intervalos por corrida (361 cuadros), sin captura/validacion:
  raster 74,45 / 70,07 FPS, p95 16,232 / 24,587 ms, tarde 9 / 26;
  selective 65,31 / 73,91 FPS, p95 17,609 / 16,747 ms, tarde 30 / 13.
  Medias 72,26 y 69,61 FPS; dispersion del control importante.
  No establece una ganancia/coste global ni aprueba C06-S/U formal.
  BVH selectivo: 24.299 nodos, 37.740 triangulos, 3.991.196 bytes.
- Build Release final en master, no cambios en juego privado, no push.
  SHA256 ACE8870D18D9C9EAEE873325A45209F41F67A20068285FB759E09E1669E1333D.
  Logs, capturas, piloto JSON, backup del binario anterior y huellas
  en No incluye/Hybrid-Light-01 (excluido).
- Proxima etapa: H3 a 1080p con control temporal, luego perfil de
  composicion por pase y experimento aislado con mismo material/calidad.
  Mantener CINE y LV optativos hasta completar A/A, C02/C03 y C06.

Ejemplo de proyecto: {"graphics":{"preset":"balanced","world_lighting":"raster"}}.
Para la capa PBR elegible, seleccionar surface_quality "high" y
world_lighting "selective". ALTO no fuerza RT, tampoco Ultra.

### H3-PT05: filtro de radiancia dentro del frame (laboratorio)
Ver [H3-PT05](H3-PT05.md) y evidencia-H3-PT05.json: integracion optativa, examen A/A y A/B UNCAPPED 720p y memoria. Promocion global pendiente de C02/C03, C06 y escena real.

### H3-PT06: optimizaciones contrastadas
Ver [H3-PT06](H3-PT06.md): dos candidatos optativos, fusion ahorra 7.5 MiB pero no acelera, stencil rapido conserva imagen pero tampoco mejora FPS. No promover; siguiente examen temporal y perfilado.

### H3-PT07: examen temporal y perfilado
Ver [H3-PT07](H3-PT07.md): mismo punto de vista exacto antes/despues de cortes, residuo de movimiento ROI -80.24%, timestamps separados 720p/1080p. Prioridad siguiente composicion del delta de radiancia.

### H3-PT08: delta compacto y temporal 1080p
Ver [H3-PT08](H3-PT08.md): candidato +2.19% FPS, Compose -1.0554 ms observado, memoria igual, 108 capturas temporales. Verde local; falta escena real y examen integral antes de master.

### H3-PT09: examen con contenido real y decision de perfil

Ver [H3-PT09](H3-PT09.md): S17 real estatico y prop animado, A/A exacto, delta max 1 RGB8; 1080p CINE no cumple 60 Hz estricto; 900p piloto 0/720 tarde. Raster sigue por defecto. No promocion automatica ni certificacion global.

### H3-PT10: luz dinamica y humo

Ver [H3-PT10](H3-PT10.md): 216 capturas 1080p; historial opaco y humo exacto vs frio, agua refractiva con diferencias max 7 RGB8. Pendiente vidrio transmisivo y cadencias 24/60 en desocclusion. No certificar global.

### H3-PT11: vidrio acotado y cadencia mixta

Ver [H3-PT11](H3-PT11.md): panel dieléctrico nativo con receta, controles ópticos y temporales 144 capturas; 24/60 independiente en proxies. Rendimiento inconcluso por GPU compartida; falta optimización localizada, humo refractado y validación global.

### H4-VRS01: VRS óptico selectivo

Ver [H4-VRS01](H4-VRS01.md): 2x2 estático solo planar, 144 capturas, reducción de pase ~66%, FPS local +3.08%. Optativo; no promover ni reducir precisión de G-buffer.

### H4-VRS02: attachment regional artístico

Ver [H4-VRS02](H4-VRS02.md): 1046 coarse/994 full con guarda y revocación, 126 capturas, 4 KiB más rastreados. Ahorro local; falta clasificación dinámica y examen en humo/deformaciones.

### H5-RVS01: jerarquia LV y reconstruccion visual selectiva

Ver [H5-RVS01](H5-RVS01.md): crate Rust independiente, oraculo CPU exacto en fixture sintetico, integracion GPU pendiente. Raster predeterminado.
