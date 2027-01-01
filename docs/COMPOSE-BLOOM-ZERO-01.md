# L24 - perfil diferencial MERIDIAN y bloom de aporte cero

01/01/2027. Autor Eddi Andreé Salazar Matos. Base 80ce415.
Candidato optativo; sin promoción de rendimiento.

## Perfil del motor actual
1080p high, 361 cuadros por variante, recorrido L22 sin combate,
UNCAPPED profile; una familia omitida solamente durante diagnóstico.
Medias de los últimos cuatro bloques GPU del pase compose:
| Perfil | ms |
|---|---:|
| A1 | 5.2656 |
| A2 | 5.4873 |
| AO omitido | 3.9894 |
| Rebote omitido | 3.7085 |
| Sol/contacto omitido | 4.5189 |
| Historial/borde omitido | 5.2667 |
| Bloom omitido | 4.2959 |
No sumar diferencias: los efectos son interdependientes. No constituyen
imágenes equivalentes ni FPS comerciales. Priorizar rebote, AO y halo.

## Cambio exacto
PLUSD_COMPOSE_BLOOM_ZERO=1. Para el camino normal de bloom, si y <=
umbral original, max(y - umbral, 0.0) es cero; omitir solo el cálculo
del numerador. Conservar total += w de cada muestra válida, mismos 16
taps, filtros, umbral, exposición y casos especiales de estudio.
La comparación !(y<=umbral) conserva el camino original para y no
ordenado; equivalencia exige HDR finito válido.
Agrupar banderas exactas existentes en present/compose_options.rs sin
cambiar su configuración. Usar bit 22 exclusivamente con NW apagada;
no ensanchar push constants ni alterar bits anteriores.

## Resultado A/B/B/A (1080p)
Mismo binario SHA C682F665F6CD49F34440976DA81AAC5E9081AB4D692A668F3D9B5A0A8E93AFB5.
Compose ms A1 5.2534 / B1 5.4810 / B2 5.4859 / A2 5.5529.
No hay mejora repetible: mantener apagado por defecto.
Dos capturas adicionales M81 a 1080p, entrada fija, 120 cuadros,
Vulkan validation: 98.19729% píxeles exactos, 100% dentro de 1 RGB8,
MAE 0.006782, máximo 1. Cero VUID/SYNC-HAZARD/Validation Error observado.
102 pruebas backend, una previa ignorada, Clippy y Release correctos.
Evidencia privada No incluye/L24-Compose-20270101-105116.
Siguiente: Post-LOD AO por huella y bloom por pirámide de halo,
no declarar victoria por omitir operaciones.
