# post · SSR (reflejos en pantalla para superficies opacas)

## Contrato experimental

`ssr.frag` es un módulo de inclusión de `scene/compose.frag`. Reusa el
raymarch de perspectiva de `water/reflejo-pantalla.glsl` (48 pasos máximos,
rayo finito y recortado antes del plano cercano); no cambia la llamada del
agua. El modo normal **no habilita SSR opaco**: el intento anterior usaba
roughness/metalness constantes y su salida era descartada por resolveEdges.

El material de prop PBR tipo 17 exporta, **solo en vistas 18–20**, el valor
1 + round(31*roughness) + 32*round(31*metalness) en el alfa de sceneLight
RGBA16F. Los 1024 códigos enteros son exactamente representables; cero
significa sin datos. Se preserva dicho alfa frente a niebla. Agua y piel
conservan sus propios significados de alfa; no se añaden bindings, targets
ni memoria por píxel. El origen del material es el atlas importado, con
los ajustes de roughness/metalness de sombreado ya aplicados.

- 18: RGB = metalness, roughness, elegibilidad del receptor.
- 19: escala de grises = confianza geométrica del acierto.
- 20: preview de color, suma radiancia reflejada acotada después de
  resolveEdges, historial e iluminación; modula por metal, roughness,
  Schlick aproximado, confianza y sombra direccional del objeto reflejado.
  Si no hay acierto, no modifica el color. Solo metal pulido; no altera
  el receptor mate ni el agua.

## Prueba reproducible

Desde la raíz:

    .\tools\validation\assets\glb_ssr_test.ps1

El fixture se genera sin activos externos (tools/fixtures/make_glb_ssr_fixture.py).
Compara una placa roja frente a dos receptores (metal pulido y dieléctrico mate).
Las cuatro capturas vienen del framebuffer real con cámara fija. Verifica
datos de material, acierto, aumento de rojo, ausencia de efecto en región
sin acierto y en receptor mate. Véase docs/VISOR-GLB.md.

## Límites

Esta vista no es un integrador PBR completo: refleja lo visible en pantalla,
usa normal geométrica, un rayo/píxel y no reconstruye el color especular del
entorno fuera de pantalla. Para roughness alta se atenúa en vez de convolución.
No hay historial específico, rayos jerárquicos, cubemap/probes especulares,
transparencia ni sustitución energéticamente coherente de IBL; no activar
por defecto sin validación temporal y presupuesto de GPU. `glslc` y
`spirv-val` compilan/validan desde build.rs.
