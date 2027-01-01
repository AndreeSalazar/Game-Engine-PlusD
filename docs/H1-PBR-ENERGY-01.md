# H1 PBR: transmisión Fresnel y balance de energía local

01/01/2027. Corrección delimitada de la iluminación puntual/de área
en atlas mundo 437. El BRDF GGX de specular ya usa reflectancia F0;
el difuso directo local omitía descontar la energía reflejada. El
candidato usa transmisión Schlick en entrada y salida, evaluando
transmisión del observador una vez y la de la fuente por luz. Reutiliza
materialFresnel para GGX y transmisión; el peso artístico de specular,
oclusión, luces, normales, metal y roughness se preservan. Solo el
atlas 437 llama sampleLocalLightsEnergy; otros materiales conservan
sampleLocalLightsWithF0/WithSpec con energía desactivada. No altera
directo solar, ambiente/IBL, SSR, agua, prácticas artísticas fuera del
bucle de emisores ni BVH. No es certificación física de todo PBR.

## Oráculo Rust (backend) y pruebas

Hemisphere midpoint quadrature, 128×256 y comprobación de convergencia
256×512 en roughness moderada. Ángulos NdotV 1/.6/.15/.025, roughness
.12/.25/.45/.65/.85, pesos spec .55/1, blanco dieléctrico; mezclas
de metal 0.4/1 y reflectancia .1/.5/1. Conserva lóbulo metálico
exacto cuando difuso=0. No certificar singularidades sin muestrear
ni capas múltiples a partir de la cuadratura.

- Máximo exceso del anterior 0.116250 (111.625% de entrada).
- Descontar solo Fresnel del medio vector todavía excede 0.051077.
- Doble transmisión: máximo reflectancia integrada 0.916592 en conjunto
  blanco muestreado; todos los casos de mezcla pasan cota y preservación.
- 3 pruebas nuevas, 110 backend +1 ignorada total, 248 app y ambos Clippy,
  formato y build Release. Oráculo CPU aislado, no cambia runtime.

## GPU RTX3060 1080p real

Control A SHA FE0B786D6CD4F42C29BA8ED7E17548A20416E15DC103DFBCC51CE32FEEE33757.
Candidato B SHA 17F824761FEF6B29C73BF3F57DDF0C681513E7684A531BD5EBA368C3A2B80993.
Mismas cartas de materiales y dos copias de Sector autorado calibrado
del hito F0. 32 capturas ×24 cuadros, sin VUID/SYNC. Luz apagada:
directo max0; paneles de cobre y oro metálicos exactos, con luz
de día/noche y final. Dieléctricos cambian deliberadamente:
MAE directa ROI 3.2561/2.7179 RGB8 noche, máximo5. En escena original
calibrada 683200 píxeles directos bajan >2, 0 suben >2; variante
metálica mismo recuento exactamente (el metal puro no cambia).
A/A y B/B directo max0, final max1. Color final de escena cambia
602915/602856 píxeles >2 hacia menor brillo; 1/0 sube >2, no
afirmar físico exacto del compositor. Mantener revisión artística.

Perfil separado 361 cuadros A/B/B/A, warmup120, 240 muestras,
sin captura/Validation:
| caso | GPU A ms | GPU B ms | p95 A ms | p95 B ms | p99 A ms | p99 B ms |
|---|---|---|---|---|---|---|
| Original |13.5100 /13.8126|13.6864 /13.9979|18.971 /19.945|19.337 /19.185|20.541 /20.741|20.538 /20.521|
| MetalVariant |13.9170 /14.0720|14.1050 /13.9177|19.498 /19.538|19.772 /19.128|20.708 /20.830|21.366 /20.306|

Media GPU original +1.32%, p95/p99 mejoran levemente dentro de deriva;
variante +0.12% GPU, p95 comparable. No alegar mejora FPS ni 60 Hz
estricto. El propósito es calidad energética local.

### Compatibilidad H2 real
4 capturas 1080p×24 (ray-hit y final A/B) con selective/RT-LOD/RT-SSR.
BVH idéntico 23831 nodos, 36888 triángulos, 3904316 bytes;
RT-LOD 37740→36888; 344387 píxeles de impacto, ray-hit 2073600/2073600
exactos, cero VUID/SYNC. El color final cambia en el sentido esperado
(MAE 1.22039 RGB8); no certifica dinámica o costo selectivo global.

Evidencia privada No incluye/H1-PBR-ENERGY-20270101-171100.
Siguiente: mips/atlas de cuatro tiles, normales y UV espejo, control
de exposición lineal/HDR, conservación solar/IBL y materiales húmedos
multicapa con referencias distintas. No reunir todo en un solo shader
ni declarar calidad AAA o estabilidad sostenida por este banco.

**Promoción delimitada:** corrección local PBR integrada en fuente tras
certificar carta, geometría autorada y ray-hit selectivo. Runtime no
instalado: evidencia física pertenece al Release de laboratorio.
