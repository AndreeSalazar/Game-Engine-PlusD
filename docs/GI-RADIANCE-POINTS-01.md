# GI-RADIANCE-POINTS-01 — radiancia por puntos selectivos

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
Fecha 2026-12-29. Autor del proyecto Eddi André Salazar Matos.
Laboratorio GI-Adaptativo-01, master intacto.

## Contrato del candidato
PLUSD_RADIANCE_HINT apunta a mapa RGBA8 de teselas 4x4, cuatro bytes
por texel. Resolución de la máscara debe coincidir con ceil(extent/4).
La máscara es una sugerencia de trabajo, no un permiso de reutilizar
datos antiguos. La fase previa prepara radiancia de fuentes en una
imagen RGBA32F, alfa 1 solo si fue preparada esta frame. El consumidor
usa la fuente actual o el cálculo original si falta. No se reutiliza
radiancia de fotogramas anteriores, no hay ghosting autorizado.
Los cálculos dependientes del receptor (facing, alcance, bloqueo,
reflectance, transporte) permanecen por separado. La fase de preparación
está incluida en Compose timestamps. Desactivada por defecto; se
desactiva para diagnosticar familias/cobertura, movimiento y NW.
Se añaden dos bindings de imagen (11 cache, 12 hint) y se mantiene
binding10 de uniform; fallback descriptor a HDR si no hay cache.
Máscara incompatible regresa al cálculo original.

## Evidencia de máscaras
S17 hint 480x270: 18,967 teselas activas; 303,472 pixeles; 518400 bytes;
SHA 5fd49394a0ce050bd727b22ac05020f12dfa984897beb4971dca381b84f15c65.
Encuentro: 55,062 teselas, 880,992 pixeles, 518400 bytes;
SHA 62e5ef991ca6b89ebbc585aebf00605e6be0c80d635c2021da9d3b1ac941614f.
Derivadas de capturas anteriores, NO un marcador GPU dinámico.
Imagen cache completa a 1080p: 33,177,600 bytes de payload teórico,
no VRAM medida. El pase rasteriza toda la pantalla, filtrando por hint.

## Resultados reales
C02 24 cuadros 1080p: S17 default contra control previo 100% exacto;
cache vs default S17 100%, Multi99.921441%, máx1/255, cero pixeles >2,
usando incluso máscara S17 para Multi, fallback preservado.
Validación sin VUID en esas corridas; SPIR-V Vulkan1.3 validado.
C06-U piloto 120 warm/240 muestras, LV12, IMMEDIATE, A/B/B/A:
- S17 A103.16/102.97 B100.58/106.85 FPS (103.065 -> 103.715), dispersión;
  tardíos A1 B0.
- Encuentro A72.45/64.39 B56.39/62.42 FPS (68.42 -> 59.405);
  tardíos A112 B305; regresión piloto clara, entorno variable.
- Timestamps separados composición total (últimos 4 bloques):
  S17 A4.546875/4.511075, B4.592275/4.733625 ms
  (4.528975 -> 4.662950, +2.96%).
  Encuentro A8.294975/7.798150, B8.394025/7.349700 ms
  (8.0465625 -> 7.8718625, -2.17%, dispersión; no corroborado por FPS).
219 pruebas (56 backend +163 bin), 1 microbench previo ignorado,
Clippy limpio con expectativa localizada del constructor de recursos,
check sin preview.
Evidencia privada GI-RADIANCE-POINTS-01.

## Decisión L10
C02 local pasa; ahorro global no demostrado, combate regresó.
Candidato apagado; no promover. Próximo: emitir únicamente las teselas
compactadas, en un draw instanciado por lista de IDs GPU y medir pase
más composición; evitar raster a pantalla completa. Después dinamizar
marcado y validar un snapshot por frame en combate. Una futura caché
temporal necesita invalidación por cambios de luz, geometría,
sombras, cámara/proyección y material; no extrapolar estabilidad.
