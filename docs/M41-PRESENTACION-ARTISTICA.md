# M41: presentacion corporal 0.1 (candidato optativo)

Objetivo: 24 Hz expresivos, 12 Hz de quietud dramatica, contactos nativos sin
interrumpir input, camara, movimiento raiz, reloj de accion o simulacion.
Esta fase es optativa: PLUSD_POSE_STYLE=1, valor normal sin cambios.

- plusd-animation::PresentationClock: muestreo en reticula temporal absoluta,
  independiente de 60/120/144 FPS de pantalla. Los relojes de zancada e idle
  se retienen, pero el peso de mezcla cambia con velocidad acotada. La fase
  de viaje nunca genera distancia artificial. Los contactos, seeks y reinicios
  usan la muestra actual. Los relojes del motor y las poses de accion PAC4
  permanecen en su ruta original; no es un solver IK.
- Session elige expresivo, quietud dramatica (tension >= .6 y marcha <= .08),
  o contacto. La camara, transform raiz, estado, colision y eventos no dependen
  de la capa de presentacion. No retener impactos ni mover la fisica.
- Line boil NPR limitado a borde de silueta del protagonista durante tension,
  a 12 pasos/s. La variante usa el intervalo -6..-5 de refugeRoute[1].z;
  -4..-3 conserva M39, tinta/mapa tienen prioridad. No deformar vertices,
  sombras, profundidad ni usar ruido de pixeles. Variacion pequena, no destello.
- Taller Blender: script tools/validation/author-moving-hold.py crea un nuevo
  .blend con rig 115 articulaciones, copiando Apoyo.blend y sin editarlo.
  Calma, Presion y Recuperacion, 3 segundos cada una, respiracion, claviculas,
  mirada y pelo secundarios. Calma/Recuperacion 24 Hz; Presion 12 Hz
  con interpolacion constante. Pies/raiz/pelvis protegidos; extremos de bucle
  identicos. Estos clips aun no se exportan ni seleccionan en el juego;
  proximo paso banco de poses y mascara secundaria con contactos validados.
  No usar estos gestos superpuestos cuando deba mantenerse un socket fijo
  sin comprobar la trayectoria de ese socket.

## Evidencia (31 dic)

- 240 pasos paralelos a 120 Hz de host con caminar, giro, parada y retroceso,
  posicion, velocidad, raiz y matriz de camara identicas. El nuevo reloj si
  modifica las muestras corporales. Gate ash 376 pruebas, Clippy y SPIR-V;
  plusd-animation 15 pruebas (4 nuevas del reloj).
- Dos recorridos Vulkan M39 Patio, copia local, PLUSD_PULSE_PRACTICE=1,
  PLUSD_VK_ENCUENTRO=pulse-study, 345 cuadros cada uno, 1280x720, 87 PNG por
  modo. Ambos validan sin VUID/sync. Los diez mensajes comparados de evento
  y streaming (carga, tres contactos y tres ragdoll, entre otros) son identicos.
  El A/B no aisla el coste ni la identidad de fondo en lluvia/particulas;
  no se atribuye toda diferencia de pixel a la animacion. Captura representativa
  modo 1 toma-0045.png; evidencia No incluye/LVC/PoseArt-20261231-1458.
- Blender 5.3.1, rig escala mundial 0.01: 615 acciones originales conservadas
  y 3 nuevas (618 al reabrir). 183 muestras clave, 219 cuadros evaluados de
  las tres variantes, 0 desplazamiento de pies/raiz/pelvis, error matricial
  extremos 0. Cabeza: ~3.6/8.9/6.8 mm de desplazamiento maximo. Copia local
  No incluye/LVC/MovingHold-Art-20261231-1459/Rei-M41-Moving-Hold.blend y JSON.
  No se cambio VOID WORLD ni el banco de locomocion original.

Siguientes puertas: clips laterales y pivotes con contactos medidos, IK
plante/peso/torso en rig y export validado, transiciones de capas de acciones
con sockets, sincronizar VFX/camara/sonido con eventos existentes, perfilar
durante recorridos reales. No resistencia larga ni reclamo de FPS.

## M41.1: puente Blender -> Rust y apoyos exactos

Exportado PLSDIR01 del nuevo .blend mediante herramientas de autoría, 115
nodos, 3 clips, 73 cuadros a 24 Hz (Presion mantiene pares a 12 Hz),
1.012.588 bytes. SHA256
f8e4eba2af5092cbfde4369f46870f9a2fdaef826a53956b82ec3580460812ea.
1.971 matrices independientes Blender/Rust comparadas, diferencia absoluta
maxima 0.00062084 en unidades de rig (no confundir con error en metros).
TRS local reconstituido max 0.00000596. El director detecto que incluso con
mascara cero renormalizaba quaternions, modificando bits de apoyo. Ahora
extremos 0 y 1 son copias exactas o identidad, sin calculo innecesario.
720 ticks con overlay cabeza/claviculas, cabeza distinta en 503 ticks,
raiz/pelvis/pies/puntas bit exactos respecto al control; fade-out devuelve
exactamente la pose base. Cargo test plusd-animation: 16; Clippy all-targets
sin errores. Ejemplo verify_hold_bank y export-moving-hold-bank.py reproducen.

Copia privada nueva del juego: PRIVADA/Blender/Rei-Arsenal-13-MovingHold.
Contiene el .blend (618 acciones), PLSDIR01, manifest y oraculo. El hash
del banco copiado coincide. El lector Rust ya entiende las tres poses;
el backend Vulkan activo usa PAC4 y todavia **no** selecciona este banco
durante la partida. La integracion posterior debe elegir clips/capas
segun estado y contactos; no sustituir locomocion ni el banco de ASTRA.
