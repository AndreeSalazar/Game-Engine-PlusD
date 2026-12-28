# World Life 0.4.1 — PIEL: contacto adaptativo de superficie

Autor del proyecto: Eddi Andreé Salazar Matos. Fecha: 2026-12-28.

## Idea

La caja ósea no decide el contacto: solo permite descartar rápido.
La superficie de autoría de Blender, deformada con los mismos pesos y
matrices que el render, es la autoridad de contacto estrecho de PIEL.
No hay red neuronal, malla sustituta ni física blanda fingida.

kaiju.skin_contact es un contrato opcional de receta v4 con support_bones,
clearance_m, max_step_m, max_adjust_m, settle_mps y triangle_budget.
No cambia las recetas previas, ni se activa en la partida original.

- Cada grupo de triángulos comparte su máscara de huesos. Construimos cajas
  conservadoras de grupo a partir de los vértices con peso positivo y la
  paleta animada. Hasta 4096 grupos, 250000 triángulos y 32768 ensayos
  estrechos por consulta, configurables dentro del presupuesto.
- Para un candidato se evalúan triángulos reales de la piel únicamente
  cuando la envolvente de grupo toca la consulta. Una caché por pose
  evita repetir el skinning de vértices. El jugador usa clip poligonal
  exacto del triángulo contra caja; escombros y estructuras rígidas usan
  clip contra los planos reales del casco convexo rotado. El contacto
  devuelve un punto en el triángulo recortado y velocidad de su pose
  anterior. La caja sola jamás dispara daño en el modo PIEL; si agota
  presupuesto se abstiene de daño y conserva bloqueo conservador.
- Muestras reales de las regiones inferiores de huesos de apoyo, elegidas
  en pose de reposo y deduplicadas espacialmente. Al posar se evalúan
  con pesos de skinning, se consulta la altura real de terreno y la
  superficie convexa por rayo vertical. Se ajusta la raíz a la restricción
  de mayor altura, con descenso limitado, tope de escalón y corrección.
  Los puntos de apoyo sustentados por el terreno absorben su fracción
  de carga; los que tocan estructura reparten la fuerza por recuento
  de muestras, no por una integral de presión de contacto certificada.
  Las extremidades levantadas no simulan peso sobre el suelo.
- Las mallas, efectos y sonidos de los huesos comparten la nueva raíz
  y las poses. El ciclo físico continúa a 120 Hz; el límite de render
  de poses de 0.3 permanece. No se han cambiado las voces originales.

## Validación real — tres escenarios separados, mismo GLB/clip

Laboratorio privado 0.4.1, control sin PIEL y dos casos con PIEL.
Con la receta de control, al tick 480 la piel más baja flota a 0.699129 m
del terreno plano. Con PIEL baja a 0.025000 m, tolerancia elegida.
En terreno ondulado, la restricción mínima de las muestras conserva
0.025 m de separación. Cero penetración de **muestras de apoyo** y
cero agotamientos del presupuesto en los dos ensayos. No se afirma
que toda la piel del animal no pueda penetrar terreno.

Modelo de 67604 triángulos, 46 grupos y 491 muestras en pies y garras.
Auditoría de los dos escenarios: 16/16 contactos de superficie y 16/16
cajas vacías rechazadas; error máximo entre puntos de colisión y piel
visual muestreada 1.907349e-6 m. Plano: 1406 consultas, 119 confirmadas,
1287 rechazadas y 419600 vértices evaluados en la caché, frente a
115055*480 potenciales si se deformara cada vértice en cada tick.
Accidentado: 240240 vértices evaluados. HOST debug plano 1.207 s por
480 ticks (incluye simulación, mezcla offline y otras consultas; no
un benchmark GPU ni una escena masiva). 202/202 pruebas ash y 149/149
WGPU, 180 cuadros Vulkan a 1280x720, estructura/formato/Clippy limpios.

M02, M03, M04 siguen con su modo marino/aéreo previo, con 3/2/5
llegadas de audio y 0/0/2 fracturas respectivamente. 60/60 assets
congelados intactos; VOID WORLD conserva 22 actores y 8 luces, sin activar
el contrato opcional. Commit local; evidencias en No incluye/World-Life-0.4.1.

## Límites y próximo refinamiento

El contacto de superficie se evalúa en pasos discretos; no ofrece CCD
triangular completo ni clasificación robusta de interior de una malla
no manifold. Se ajusta la raíz, no cada extremidad: en pendientes fuertes
otras patas pueden quedar levantadas. El siguiente afinamiento es
cinemática inversa de extremidades y bloqueo de apoyos durante la marcha,
con los mismos triángulos reales como verificador; cuerpos blandos,
deslizamiento y grandes mapas requieren presupuestos aparte.
