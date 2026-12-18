# Nieves en Vulkan nativo

## Abrir en Windows

Desde la raíz del repositorio, ejecuta `tools\NievesVulkan.cmd`. El visor abre
el sendero frente al refugio. **WASD** camina; **clic** captura el ratón y
**Esc** lo libera. **F6** alterna la vista a pie con una vista alta y **E**
conserva el salto de laboratorio entre Refugio y Torre. No es el portal
con sensor del sandbox original.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\plusd-nieves-bench.ps1 -Backend ash -Cycles 21 -GpuMemory -StreamedFirst
```

Añade `-RebuildTerrain` para reconstruir el terreno en cada salto en el **mismo**
renderer ash. Omite `-GpuMemory` si no tienes NVIDIA. Usa `-Backend vulkan`
para conservar la referencia WGPU sobre Vulkan, no para arrancar ash.

## Organización y contrato

| Dueño | Responsabilidad |
| --- | --- |
| `src/nieves_fixture.rs` | Grupos, plantación extra y posición de cámaras compartidos por ash y WGPU. |
| `src/vulkan/nieves/` | Abrir el manifiesto, preparar los payloads en CPU, orquestar saltos y registrar la primera presentación. |
| `GPU/VULKAN/plusd-vulkan/src/present/static_sectors.rs` | Mallas nativas, sincronización y dos ranuras para terreno y props, sin rehacer pipelines al cruzar. |
| `src/benchmarks/` | Referencia del sandbox WGPU, que conserva su portal y controles normales. |
| `projects/Test 3D World/Labs/Nieves/` | Una sola fuente de modelos, posiciones, relieve y mapas de color para ambas rutas. |

El coordinador prepara páginas con los mismos cinco workers y decodifica los GLB
en paralelo con el terreno cuando hacen falta. Los dos sectores tienen 43
decoraciones cada uno, más su marco. ash agrupa las decoraciones estáticas y
decodifica cada GLB distinto una sola vez por sector. La presentación instala
los buffers y no cambia de cámara hasta que estén listos. Al volver con caché
se seleccionan los buffers residentes; no se vuelve a generar terreno ni a
decodificar modelos. La caché tiene sólo dos destinos, no es un sistema de
expulsión de recursos para mundos arbitrarios.

**Alcance visual:** terreno paginado, nieve/roca por píxel, materiales en
decoraciones GLB opacas y luz local. Siguen pendientes las máscaras del
follaje en las sombras y la navegación por interiores. No comparar
FPS entre renderers como si dibujaran el mismo trabajo.

## Salida del carril

- Cada modo de 21 ciclos emite 42 saltos, dos primeras visitas y dos resúmenes
  con 20 retornos por destino. Los JSONL separan terreno CPU, lectura y
  decodificación, ensamblado, activación y pausas entre cuadros. El marcador
  termina en la presentación Vulkan, no en el escaneo físico del monitor.
- En modo caché, los regresos deben registrar cero páginas y modelos cargados.
  Sin caché, cada salto debe generar 169 páginas incluso si se conservan props.
- Windows, RTX 3060, 1600 × 900: compilación sin WGPU, Clippy nativo sin
  advertencias, 11 pruebas del binario nativo; 21 pruebas del sandbox en la base de referencia. La corrida corta con
  validación Vulkan completó los 8 saltos sin mensajes de error de la capa.
  La prueba automática verifica presentación, no paridad visual.

Las corridas nuevas y sus resúmenes se generan en `target/nieves-bench/`. La primera
visita no implica un SSD frío; el sistema operativo puede tener archivos en
caché. El pico de NVIDIA que mide el script corresponde al adaptador completo,
no al consumo aislado de este proceso.


### Medición de la caché anterior al material PBR, 2026-12-18

Mismo renderer ash, RTX 3060, 1600 × 900, cinco workers, 21 ciclos por modo.
Resultados de carga al llegar (streamed):

| Destino | Primera visita, caché habilitada | Regreso, caché p50 | Regreso, reconstrucción p50 |
| --- | ---: | ---: | ---: |
| Refugio | 104,8 ms | 12,2 ms | 87,0 ms |
| Torre | 94,5 ms | 11,9 ms | 61,1 ms |

Los 40 regresos con caché no generaron páginas ni cargaron modelos. Sin caché
se regeneraron 169 páginas por salto. El mayor hueco durante una transición
en el recorrido con caché fue 18,6 ms. Las muestras están archivadas localmente
en `No incluye/Evidencia/Nieves-ash/2026-12-18/`.

## Calidad visual: material del suelo

El modo nativo usa por defecto nieve y roca **por píxel**. Usa el color sRGB,
normales, rugosidad y oclusión de los cinco PNG del proyecto. Los mapas se
empaquetan al iniciar en cuatro texturas con mips; el color se reduce en luz
lineal y los canales de superficie no pasan por gamma. El shader combina los
materiales por pendiente y huella del sendero, con detalle de normal atenuado
en la distancia. No cambia los mapas ni el shader de Costa.

Para una comparación reproducible, añade `-VertexSnow` al benchmark ash para
usar el color por vértice. Para abrir el control manual del mismo encuadre:

```powershell
cargo run --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan -- --nieves 'projects/Test 3D World/Labs/Nieves' --surface vertex
```

### Medición A/B, 2026-12-18

RTX 3060, 1600 × 900, cinco workers, 21 ciclos por modo de carga y superficie.
La mediana de las medias de 60 cuadros del pase de escena GPU fue 3,42–3,48 ms
con color por vértice y 3,46 ms con nieve y roca por píxel. Son medidas del
pase, no del cuadro entero. El p99 de cuadros estabilizados fue 13,2–13,9 ms
en el control y 13,0–13,7 ms en PBR. En estas corridas no se distinguió
un aumento claro del coste. El arranque, los saltos y las pruebas no
sustituyen la revisión visual. Evidencia local:
`No incluye/Evidencia/Nieves-ash/2026-12-18/materiales-pbr/`.

### Qué falta para una escena de referencia

1. **Refugio, roca y abetos:** materiales GLB por píxel y máscaras de follaje,
   empezando por tres superficies (madera, metal y agujas), sin rehacer los assets.
2. **Luz y cámara:** comprobar luz rasante en la nieve, silueta del árbol y
   contacto de sombras en la entrada del refugio. Usar el mismo encuadre y
   exposición en las comparaciones.
3. **Estabilidad:** comparar en movimiento y durante el salto, y preservar
   un p95 de intervalos de 16,7 ms o menos como primer objetivo de 60 FPS
   en la RTX 3060. Extender sólo los materiales y pases que pasen ese corte.

## Materiales de los modelos GLB en ash

El refugio, la torre y los abetos nativos usan albedo, normales y factores de
rugosidad/metal del GLB por píxel. Los abetos propios usan geometría opaca y
factores del material donde el GLB no trae mapa. El atlas común se prepara al
abrir la escena: hasta 64 slots de 224 × 224 texels útiles con bordes y seis
mips en dos imágenes de 2048². Una vez listo, las visitas cargan geometría y UV
sin volver a decodificar sus imágenes. El modo de control es `--prop-material
vertex` o `-VertexProps` en el script de benchmark ash.

Es un corte de materiales **opacos**: no incluye todavía mallas con máscara
de alpha en sombras, mapas de oclusión ni emisión por píxel en los modelos.
El atlas del entorno no modifica el de personajes de Costa.

### Fab local

`tools\NievesVulkanFab.cmd` incluye los tres GLB de nieve ya preparados en
`Assets/Imported/Fab/` y colocados con `ProjectSettings/LocalModels.json`:
Snow Embankment, Snow Pile y Rocky Snow Pile. Son tres decoraciones adicionales
del refugio (46), no de la torre (43). Si no están instalados, abre el lanzador
normal `tools\NievesVulkan.cmd`. No hace falta abrir Epic para los ya
descargados. Para una corrida automatizada, añade `-FabLocal` al script con
`-Backend ash`.

Para llevar otro recurso al proyecto, verifica que su adquisición permita
usar los archivos fuera de Unreal. Si Fab ofrece GLB, Epic documenta la
[exportación a disco](https://dev.epicgames.com/documentation/es-es/fab/exporting-assets-from-fab-in-launcher).
Los recursos locales y el manifiesto local quedan ignorados por Git; la
licencia de PlusD no los cubre.

En el recorrido corto con los tres escaneos, quitar la segunda decodificación
de imágenes redujo la primera llegada al refugio de **492 a 113 ms**. El
atlas de los escaneos sigue teniendo coste al arrancar; la medición no implica
leer de un SSD sin caché.

## Recorrido exterior

`tools\NievesVulkan.cmd` abre sobre el sendero, a altura de ojos. **WASD**
mueve, **clic** captura el ratón y **Esc** lo suelta; las **flechas** también
miran. **F6** alterna la altura a pie con una vista alta. **E** conserva el
salto de laboratorio entre los dos sectores. El suelo se consulta en el
Atlas y el refugio y la torre usan cajas de colisión de exterior. Esta
prueba no incluye interiores, físicas de personaje ni streaming infinito al
caminar fuera del sector.

El farol usa el bloqueador que ya estaba definido en la escena para que la
luz no atraviese el refugio. Este modo de luz se aplica a la vista manual,
no al benchmark automatizado de teletransporte. Costa conserva su perfil.

En la RTX 3060, el control reproducible `--walk-check` llevó la cámara por
tres puntos del sendero hasta el exterior del refugio, a 1600 × 900:
362 cuadros enviados a presentación y **13,14 ms** de p95 de intervalo entre
cuadros, con validación Vulkan. No sustituye la revisión visual del farol
desde ambos lados de la pared. Los datos se guardaron en
`No incluye/Evidencia/Nieves-ash/2026-12-18/recorrido-exterior/`.
