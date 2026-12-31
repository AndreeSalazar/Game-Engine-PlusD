# H1 - calidad visual LVC: 31 diciembre 2026

## Contratos verificados en el laboratorio Vulkan RTX 3060
- Reflejos agua LVC 0.1/0.2/0.3: agua plana no genera espuma de costa;
  el reflejo se filtra sin sustituir la silueta por cielo; cámara reflejada
  participa en demanda geométrica y cadencia de clips. Ver README de agua.
- Materiales húmedos: un atlas de cuatro slots PBR; atlas_tile (0..3) es
  independiente de wet. El acabado recubierto se preserva en vertical
  sin charcos, salpicadura horizontal ni SSR de charco. La normal geométrica
  decide acumulación; la rugosidad/metal se conservan por material.
  Los dieléctricos porosos y metal mojado tienen respuesta diferenciada.
  Estilizado, no BRDF de multicapa físico certificado.
- Vidrio: preserva radiancia planar del agua en la muestra refractada
  sólo cuando el productor planar corrió en ese cuadro. Mantiene
  Fresnel/absorción y fallback sin plano. No pretende conservar SSR
  completo, sombras compuestas ni humo detrás de vidrio.
- Luces de área: al cambiar orientación/forma se invalida historial;
  no se permite reutilizar radiancia con historia inválida. El setter
  adaptativo aún no admite spotlight indexado.

## Evidencia
RTX 3060, 1280x720, pruebas cortas sin VUID/error observado:
- Materiales: 6 tomas de 24 cuadros (2 legacy control; 4 candidato:
  legacy/seco, legacy/lluvia, cuatro atlas explícitos/seco/lluvia).
  En carta sintética, paredes y metal/dieléctrico distinguidos; nueva
  sintaxis comprobada por 2 pruebas Rust. No certificar porosidad real.
- Vidrio/agua/humo: control/candidato 216 capturas cada uno, 6 modos.
  849 píxeles elegibles de solapamiento; diferencia planar >2 RGB8
  bajo vidrio: 0 -> 849; 33.177.600/33.177.600 píxeles repeat exactos;
  primer plano 28/28 intacto, límites de pane 28/28, pane off exacto.
  Este examen no ordena ni refracta correctamente humo tras pane.
- Luz dinámica: 640 cuadros sin cache temporal y 640 con cache opt-in;
  los 8 pares capturados en cada modo (hot vs forced reset) fueron
  pixel-exactos. Tres inversiones de luz alteraron 400.118 píxeles
  cada una. No medir FPS con estos bancos.
- Controles ash: fmt, Clippy -D warnings, 348 pruebas aprobadas, 1 ignorada.
  plusd-lvc: 33 pruebas separadas. Release Vulkan compilada.

## Reproducir
- tools/validation/wet_material_fixture.py OUT [--legacy] [--rain].
  Motor --project OUT --resolution 1280x720 --surface-quality high,
  PLUSD_VK_FRAMES=24, PLUSD_VK_CAPTURA_PNG=PATH, validación.
- tools/validation/cine-glass-qa.py EXE OUT 1280 720 --water.
- tools/validation/area_light_history_qa.py ROOT EXE OUT [--temporal].
- Evidencia local: No incluye/LVC/WetMaterialCandidate-20261231-1315,
  GlassWaterCandidate-20261231-1315 y TitanLightingCandidate-20261231-1315.

## Próximas puertas, sin declarar madurez global
- Composición lineal HDR única de sólidos/agua/SSR/sombras y humo detrás del
  vidrio, profundidad del pane para partículas frontal/posterior.
- Profundidad de shadow cascades 800 m (límite actual). Ensayo optativo
  4096 m con receptor visible y caster a 900 m sobre eje solar; conservar
  800 por defecto y bias en metros, validar cache/fresh y no degradar
  precisión cercana. No afirmar sombra completa de titán de 180 km.
- RT-LOD independiente del raster: conservar silueta/oclusión/material y
  emisores críticos, geometría de intersección/admisión por error,
  presupuesto de rayos adaptativo y fallback. Verificar BVH y niveles
  reales antes de afirmar que el director los comparte.
- Prueba misión oficial con Rei animada; estabilidad 30–60 min sólo al
  finalizar las mejoras de calidad, por decisión de Eddi.
