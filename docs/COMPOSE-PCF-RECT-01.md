# COMPOSE-PCF-RECT-01 — rectangulo interior de peso exacto

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
Fecha: 2026-12-29. Laboratorio GI-Adaptativo-01. Autor del proyecto: Eddi Andree Salazar Matos.

## Contrato
Activacion experimental PLUSD_COMPOSE_PCF_RECT=1 (bit 7 de oldLens.y).
Radio fijo 2.0 y huella original 5x5 enteramente dentro de la textura.
Para cada eje, delta>=0 implica peso nulo en -2; delta<0 implica peso nulo en +2.
Se recorren 16 taps en el orden original, sin clamp ni rama por muestra.
Radio variable o borde conserva el filtro original; no se cambia resolucion,
geometria, sesgo, penumbra o composicion. A/B independiente de EXACT_PCF y EXACT_SUN.
Valores finitos: 9/25 lecturas omitidas (36%) SOLO por invocacion elegible.
No es una reduccion del 36% en toda la GPU. La combinacion de flags y NW activa
no se ha validado; no promover este empaquetado a produccion.

## Evidencia
- glslc y spirv-val Vulkan 1.3 correctos.
- Oraculo CPU: 24,155 pares f32 exactos, 12,197 interiores, 11,958 fallback,
  109,773 taps omitidos; cubre bordes, empate, radios fijos, texturas 4-4096.
- C02 local, 24 frames, misma entrada, A/B: S17 720p y 1080p 100% RGB;
  Multi 1080p 99.947193%, maximo 2/255 y cero pixeles >2. Sin VUID/error observado.
- C06-U piloto 1080p IMMEDIATE, 120 warm + 240 muestras, A/B/B/A:
  S17 A 109.30/113.60 FPS, B 107.49/113.07 (111.45 -> 110.28, -1.05%);
  Encuentro A 65.80/65.55, B 65.96/65.74 (65.675 -> 65.85, +0.27%).
  S17 cero tardios; Encuentro 45 A contra 60 B, p95 16.809/16.892 A,
  16.816/16.883 B. No es aprobacion C06 completa.
- Timestamps separados, ultimos cuatro bloques: composicion Encuentro
  A 7.547300/7.568100 ms; B 7.501825/7.479925 ms.
  Promedio 7.5577 -> 7.490875 ms (-0.88%); demasiado pequeno para
  concluir beneficio general, con dispersion y FPS sin mejora clara.
- 55 pruebas backend + 161 pruebas bin; un microbenchmark previo ignorado.
  Clippy lib/probe y bin limpio.
Evidencia privada: No incluye/GI-Adaptativo-01/COMPOSE-PCF-RECT-01.

## Decision L10
C02 local cumple. Beneficio de rendimiento no demostrado. Candidato optativo,
apagado por defecto; sin promocion a master. Evitar seguir afinando conteos
sin prueba de impacto: medir composicion por subfamilias antes de elegir
el proximo cuello de botella. No se certifica CINE ni un lanzamiento.
