# RT-LOD 0.1 / 0.2: representación de rayos independiente

31 diciembre 2026. PlusD Vulkan puro, software RT, sin RayQueryKHR.
Estos pilotos son optativos en CINE estático. No son un RT hardware,
un reemplazo de la malla Raster, ni una garantía de todo VOID WORLD.

## 0.1 Geometría de intersección certificada
PLUSD_RT_LOD=1 activa el reductor de cuadrículas rectangulares coplanares
de material autorado 438. Se exige cobertura de cada celda con dos
triángulos complementarios, tint/PBR idéntico, winding coherente, sin
degenerados/huecos/solapes/seams ambiguos. Se conserva la envolvente y
no se aproxima una superficie curva. Lo no probado conserva sus
triángulos. Emisores no se reducen: el orden y valores numéricos de su
CDF se reconstruyen a partir de la referencia CPU, con rechazo si
falla la identidad. Coste actual: un pack CPU adicional al preparar
un grupo estático cuando hay reducción. No confundir paquete de
geometría RT con memoria VRAM total, ni extrapolar a carga SSD.

- El Raster mantiene vértices, material, UV y todas sus caras.
- El BVH es independiente de la representación visual; no culling
  por cámara principal de objetos que puedan iluminar/reflejar u ocluir.
- La ruta por defecto sigue siendo el BVH completo (flag optativo);
  no se aplica automáticamente a meshes animadas, material 437 o
  grupos múltiples; son puertas posteriores.

### Examen real de GPU, RTX 3060, 720p
32x32 con sólidos, huecos, costuras y agua; 64x64 sólido/hueco.
Todas las capturas A/B superaron el gate fijado antes de mirar datos
(MAE RGB8 <=0.20 y >=99% de píxeles dentro de una unidad RGB).
Máxima MAE por cuadro 0.000167, mínimo dentro de 1 RGB 99.99848%.
El grupo conserva cuatro triángulos emisores; entrada Raster idéntica.
El hueco del oclusor fuera de encuadre cambió 307.958 píxeles de ROI
tanto antes como después; el control sin planar también cambió 22.938
píxeles. Esto no certifica reflejo especular RT en CINE (difuso),
sino la convivencia del reflejo planar con el BVH reducido.

| Fixture | Triángulos BVH A -> B | Bytes de paquete A -> B |
| --- | ---: | ---: |
| 32 sólido / reflejo | 6.160 -> 22 | 638.188 -> 2.428 |
| 32 hueco | 5.872 -> 1.780 | 612.428 -> 183.388 |
| 32 costura | 6.160 -> 2.068 | 638.188 -> 212.188 |
| 64 sólido | 24.592 -> 22 | 2.563.868 -> 2.428 |
| 64 hueco | 23.440 -> 7.060 | 2.453.788 -> 732.348 |

QA 504 cuadros más regresión final 144 (648), validación Vulkan sin
error observado. A/B/B/A perfil sin capturas, 240 cuadros por paso,
RTX 3060, 60 FPS objetivo, mediana de las últimas dos ventanas por
pasada, no FPS de juego completo:
- 64 sólido pase escena 12,6831 -> 4,8378 ms (-61,86%).
- 64 hueco 11,81235 -> 7,15305 ms (-39,44%).
- 4 pruebas del reductor; fmt, Clippy -D warnings, Release.

## 0.2 Perfil perceptual de rayos secundarios
PLUSD_RT_LOD_RAYS=1 añade flag de BVH sólo al modo difuso de 16 muestras
(CINE indirect mode 2). Se calcula la huella mundial de píxel con
derivadas antes de ramas divergentes, y distancia del receptor. Un
peso continuo baja de 16 a 4 con huella .025 a .20 metros/píxel y
distancia 8 a 24 metros; detalle resuelto o cercano conserva 16.
Las direcciones usan un prefijo anidado y peso fraccionario de transición;
presupuesto completo conserva orden nativo. Directo NEE, emisores,
oclusión, límites de BVH y path mode 3 quedan intactos. Se preserva
fallback frente a intersección incompleta. No entrenamos la GPU ni
apagamos luces directas por distancia.

Prueba 4 cámaras (cerca, lejos, zoom, 50 habitaciones sintéticas con
1.600 triángulos RT y 200 de emisión, misma malla):
- ROI cerca: 99.9893% píxeles exactos, 100% dentro de 1 RGB.
- ROI zoom: MAE 0.1596/255; peak 34; no certificar identidad.
- ROI lejos: MAE 3.3795/255; ROI estrés MAE 3.8573/255, peak 73.
- Perfil A/B/B/A estrés, 240 cuadros por pasada, mediana pase escena
  4.68625 -> 3.2579 ms (-30,48%). CINE mode 2 sin reducción geométrica.
- 8 capturas finales, 288 cuadros, validación Vulkan sin error observado.
La diferencia lejana es una decisión artística optativa, no prueba
de equivalencia física: retener por defecto 16 muestras y ajustar
calidad percibida con movimiento, FOV, exposición y reflejos. No
certificar parpadeo ni cazar FPS con cambio de calidad no autorizado.

## Leyes pendientes
1. Separar representación RT por objeto/sector de Raster; versiones
   low/medium/high realmente certificadas, errores de posición, normal,
   material, sombra y emisión. No basta usar LOD visual sin pruebas.
2. Prioridad por huella real, importancia artística y contribución de
   rayos; conservar oclusores/emisores detrás y reflejados.
3. Streaming predictivo del paquete RT, retiro por generación/fence,
   presupuesto RAM/VRAM y sustitución atómica sin CPU pack doble.
4. Rayos secundarios, reflexión, refracción y GI con perfiles de calidad;
   validar transiciones al girar/zoom rápido, luz cambiante y pérdida de
   detalle, no convertir defectos físicos en efectos sin permiso artístico.
5. Grupos múltiples, geometría skinned y titanes con coordenadas grandes;
   sombras macroscópicas separadas; no asumir 180 km.
6. Hacer pruebas de misión, otra GPU y 30–60 minutos al final, no ahora.

## Reproducción
python tools/validation/rt_lod_qa.py ROOT EXE OUT --grid 32 --seam
python tools/validation/rt_lod_qa.py ROOT EXE OUT2 --grid 64 --quick
python tools/validation/rt_ray_budget_qa.py ROOT EXE OUT3
Pruebas CPU 353 controles ash, un ignorado; no confundir con 33 LVC
del examen anterior. Evidencia local No incluye/LVC/RTLODQA-20261231-1325
y RTRayBudget-20261231-1327. Los scripts de QA son sintéticos, no
contienen assets del juego oficial.

## 0.3 - RT del mundo voxel/PBR (31 diciembre, 13:44)

PLUSD_RT_LOD=1 extiende la certificación al paquete kind=1 del
transporte selective de mundo. Admite 9 y 437 con tinte uniforme,
conserva emisores 436 y exige el mismo código de atlas (tile + wet)
por triángulo 437 antes de fusionar. Ausencia de UV, costura o color
variable impide certificar el grupo. Raster y UV se conservan. No hay
CDF de emisores en kind=1, por lo que sólo se construye un BVH final;
no hace el doble pack del piloto CINE. Sigue un único grupo estático
en la ruta normal; no es streaming de BVH por sectores todavía.

RTX 3060, 1280x720 high, 8 pruebas de 36 cuadros (288 cuadros),
software RT real, validación sin VUID/error observado:

| Caso | Triángulos Raster | BVH A -> B | Paquete bytes A -> B | Píxeles exactos |
| --- | ---: | ---: | ---: | ---: |
| Sólido | 1208 | 1208 -> 68 | 123836 -> 7436 | 99.98763% |
| Hueco | 1208 | 1208 -> 1080 | 124156 -> 108716 | 99.99826% |
| Costura atlas | 1208 | 1208 -> 1148 | 123836 -> 116636 | 99.97906% |

Todos los RGB8 dentro de 1; diagnóstico ray-hit: 12.124 píxeles
no negros, comparación 921.600/921.600 exacta. Dos pruebas adicionales
Rust de atlas, tint y material. A/B/B/A 240 cuadros por pasada, escena
mediana 0.8329 -> 0.8426 ms (sin ahorro temporal probado, variación
solapada). Ahorro de payload BVH sólido 93.995%, no VRAM total.
Controles ash 355 pruebas, 1 ignorada; fmt, Clippy, Release.

Reproducir fixture: python tools/validation/rt_lod_world_fixture.py OUT
Luego abrir OUT/solid, OUT/hole, OUT/seam con --surface-quality high
--world-lighting selective. Comparar PLUSD_RT_LOD=0/1 y
PLUSD_SHADOW_STAGE=ray-hit; captura fija y validación. Evidencia local
No incluye/LVC/RTLODWorld-20261231-1341.

## Próxima investigación: RT selectivo y transición híbrida
- AMD [Classifier](https://gpuopen.com/manuals/fidelityfx_sdk/techniques/classifier/)
  y [SSSR](https://gpuopen.com/fidelityfx-sssr/): clasificación regional,
  material y huella, seleccionar rayos en vez de aplicar a toda la pantalla.
- [GPU compressed wide BVHs](https://research.nvidia.com/publication/2017-07_efficient-incoherent-ray-traversal-gpus-through-compressed-wide-bvhs):
  estudiar ancho/compresión de BVH y tráfico; medir en la variante shader propia.
- En world-atlas.glsl el peso del reflejo RT decrece 16..23 m pero el
  indicador signed wetMask puede excluir SSR antes de que se desvanezca
  la contribución RT. Examinar transición de rutas, proteger diagnóstico
  y reproyección temporal; no aceptar un salto como estilo artístico.
- No confundir los métodos de hardware de fabricantes con implementación
  software nativa de PlusD. Usar pruebas visuales antes de promover.
