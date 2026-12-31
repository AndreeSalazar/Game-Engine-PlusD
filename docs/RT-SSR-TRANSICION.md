# RT-SSR: transicion optativa 0.1

El material 437 de atlas mojado usaba el signo de sceneLight.a para
desactivar SSR en cualquier impacto BVH, incluso cuando la mezcla con RT
se aproximaba a cero (16 a 23 m). Se conserva ese signo para diagnostico,
historia y rechazo de reflectores humedos. Cuando PLUSD_RT_SSR_BLEND=1 y
PLUSD_LIGHTING=selective, el packet de mundo (tipo 1) usa el bit 128 para
publicar la cobertura real del RT en sceneMotion.z, con tag w=-3 en 437.
El compuesto evalua SSR con el film original y multiplica por (1-cobertura).
Sin hit, sin flag o en Raster se mantiene la ruta antigua. No reutiliza la
huella del agua; no cambia CINE, animaciones o la geometria BVH.

La mezcla no es un estimador fisicamente igualado de IBL: SSR existente
sigue siendo aditivo y limitado por su propia confianza, oclusion y rango.
Retiene su valor artistico sin sumar la contribucion SSR completa cuando
RT ya domina. La prueba corta verifica tres encuadres estaticos, no
certifica la continuidad en movimiento, calidad universal ni ganancia FPS.

El slot de luz de mundo se reserva solo tras construir un packet valido;
si falla upload o pipeline, se libera la reserva, permitiendo probar otra
capa sin dejar un marcador BVH ficticio. El modo Raster sigue siendo valido.

## Evidencia 31 dic 2026, RTX 3060, Vulkan 1.4.341

Herramienta: tools/validation/rt_ssr_handoff_qa.py, 18 capturas 1280x720,
36 frames por captura (648 frames), RT-LOD=1, validacion Vulkan sin VUID.
Cada posicion usa un par A/B de ray-hit, reflections y final.
Los tres ray-hit son identicos pixel por pixel (no se cambia interseccion).
En el diagnostico SSR no cambio un solo pixel fuera de los impactos RT.

| z de camara (m) | impactos RT | pixeles con SSR recuperado |
| --- | ---: | ---: |
| 9 | 57120 | 12224 |
| 20 | 20951 | 13281 |
| 26 | 10934 | 6237 |

Salida local: No incluye/LVC/RTSSR-final-20261231-1357/result.json.
Clippy, fmt y gate ash aprobados. Pendiente barrido continuo, reflejo
fuera de pantalla / SSR miss, carga combinada con vidrio y humo, y
presupuesto GPU antes de elegirlo por defecto. Resistencia final no iniciada.
