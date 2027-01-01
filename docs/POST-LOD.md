# Post-LOD: AO y Bloom por influencia visual

01/01/2027. Autor Eddi Andreé Salazar Matos. Dueño de la política:
plusd-lvc/post_lod. Vulkan ejecuta el contrato por píxel; no otro Director.
Estado: propuestas de madurez y referencia CPU. La exactitud, la
calidad perceptual y el coste de GPU son puertas independientes.

## AO-LOD
| ID | Ley | Puerta |
|---|---|---|
| A01 | Radio en metros y huella proyectada en píxeles, no distancia sola. | Variar FOV/720/1080, misma huella = misma decisión. |
| A02 | Conservar contacto de pies, paredes y objetos relevantes. | Captura y secuencia en primer plano. |
| A03 | Separar contacto y oclusión ambiental ancha. | Comparar bandas por separado. |
| A04 | Radio coherente con escala original del material. | No confundir metros y píxeles. |
| A05 | Alta densidad cerca de discontinuidades de profundidad/normales. | Siluetas, escaleras, objetos finos. |
| A06 | Menor densidad donde la huella es subpíxel o pequeña. | Banda de fade cero no aporta; resto con error medido. |
| A07 | Presupuesto anidado 3/6/12 tapas con peso total conservado. | Prueba de pesos y transición; no garantiza igualdad visual. |
| A08 | Resolución regional menor solo con reconstrucción bilateral. | No ocluir a través de bordes. |
| A09 | Resguardar piel, cabello, ojos, películas húmedas e interiores críticos. | Conservan referencia; revisar borde dinámico. |
| A10 | Historial solo cuando profundidad, normal, material y época coinciden. | Desoclusiones y objetos dinámicos. |
| A11 | Mezcla continua 3→6→12, sin salto al girar o acercarse. | Secuencia y métricas temporales, no captura sola. |
| A12 | Invalidación por cambio de dependencia, iluminación y generación. | Rechazo de historial obsoleto. |

## Bloom-LOD
| ID | Ley | Puerta |
|---|---|---|
| B01 | Luminancia/radiancia y emisión, no distancia. | Neón lejano no desaparece. |
| B02 | Núcleo brillante y halo difuso independientes. | Conservar puntos finos en cada cámara. |
| B03 | Omitir contribución exactamente cero; mantener denominador. | Equivalencia RGB, NaN/ruta especial conservada. |
| B04 | Pirámide de halo por radio en pantalla. | Capturas A/B por anchos y energía. |
| B05 | Proteger ojos, neones, señales y VFX importantes. | Motivo visual y brillo intactos. |
| B06 | Halo amplio a resolución reducida, extracción de emisores completa. | Sin perder un emisor de subpíxel. |
| B07 | Conservar energía relativa/exposición; no recortar color arbitrario. | Mismo receptor y luz. |
| B08 | Filtros separables si se valida el error y coste total. | Medir paso adicional y memoria. |
| B09 | Evitar sangrado no intencional en bordes. | Pruebas de silueta. |
| B10 | Estabilidad bajo lluvia, partículas, rotación y exposición. | Secuencia p95 y diferencia temporal. |
| B11 | Presupuesto por región, no apagar fuentes por estar lejos. | Comparación de contribución a cámara/reflejos. |
| B12 | Mezcla gradual de niveles de halo. | Evitar cambios repentinos de brillo. |

Prioridad: L24 bloom de contribución cero (exacto), AO-LOD anidado
(piloto artístico optativo), luego pirámide bloom con extracción HDR
y reconstrucción (todavía no implementada), historial comprobado,
presupuesto MASTER CPU/GPU, perfiles y otras GPU. No promover por
un recorte de muestras ni por FPS promedio. Nunca vincular efectos
artísticos a existencia física, daño, mision o colisión.

## Piloto AO-L1
PLUSD_POST_AO_LOD=1, solamente vista normal y night vision apagada.
Bit 23 del word de composición; todos los bits enteros existentes
siguen bajo 2^24, sin ampliar ABI. La ruta crítica conserva referencia.
Umbrales huella proyectada 2,5→5 px (3→6) y 6→12 px (6→12);
peso 4 en cada cuarto tap, 2 en pares y 1 en todos; mezcla conserva
peso total de 12. Un peso cero no ejecuta ese tap. No se altera radio,
sesgo de profundidad, hit de geometría, orden de taps restantes,
sombras, niebla ni VFX. La energía estadística de muestras se conserva
por peso, no la imagen exacta con menos muestras. Materiales de
personaje 3–6, atlas húmedo 437, interiores y Nieves protegidos.
Bandas con fade cero pueden descartarse sin alterar el resultado;
la ruta crítica puede conservar el trabajo de referencia.

La referencia Rust en plusd-lvc/post_lod prueba 1900 puntos de mezcla,
pesos, protección y niveles de halo de Bloom; el shader AO es el
consumidor conceptual de las mismas reglas y umbrales. La pirámide
Bloom dispone de un piloto Vulkan opcional: [Bloom-LOD 0.1](BLOOM-LOD-01.md).
Pruebas de salida: LVC, Vulkan, Clippy, Release, captura y perfil A/B/B/A
en MERIDIAN a 1080p. Si la diferencia perceptual resulta visible en
primer plano o no se gana tiempo repetiblemente, conservar optativo.

## Evidencia AO-L1 01/01/2027
Mismo Release SHA C69355598AA4B551CA6F6C7F7A02578486848F53B19348A382C3BCD717A8932B.
1080p high, copia de MERIDIAN L22, profile, 361 cuadros por pasada;
media de cuatro bloques GPU por corrida, A y B mismo binario.
| Variante | Compose ms | p95 ms | p99 ms |
|---|---:|---:|---:|
| A1 | 5.3672 | 16.825 | 17.461 |
| B1 | 5.2812 | 16.574 | 17.205 |
| B2 | 5.2637 | 16.858 | 17.560 |
| A2 | 5.5229 | 17.236 | 17.612 |

Media compose A 5.44505, B 5.27245 ms: -3.17% en este pase,
NO -3.17% en GPU total. P95/p99 no cierran por completo el objetivo de
16,67 ms. 1444 cuadros profile, sin certificación FPS comercial.
Capturas con Vulkan validation: recorrido 240 cuadros cada A/B,
99.9631% píxeles dentro de 2 RGB8, MAE 0.01038, máximo 14, p99 1.
ROI primer plano y pies 100% dentro de 1 RGB8; ROI Rei 99.9967% dentro
de 2, máximo 10. M81 episodio, 120 cuadros por A/B,
99.7905% dentro de 2, MAE 0.02836, máximo 26; no igualdad garantizada
ni atribución de todos los píxeles a AO (escena dinámica).
720 cuadros con validation y cero errores observados; 2164 totales.
36 pruebas LVC, 102 Vulkan, un microbenchmark previo ignorado,
Clippy y Release correctos. SG LVC 7 archivos/6 dependencias,
sin ciclos en ese alcance; cache aviso 183. SG no resolvió includes
GLSL y no se anuncia cobertura de shader por ese mapa.
Evidencia privada No incluye/POST-LOD-20270101-110021.
Modo experimental, apagado por defecto. Existe un piloto de pirámide Bloom de halo;
su promoción, presupuesto dinámico e historial siguen abiertos en B04/B06/B08;
las 24 reglas no se marcan completas por estas pruebas.
