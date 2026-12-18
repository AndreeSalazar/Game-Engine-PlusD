# Nieves en Vulkan nativo

## Abrir en Windows

Desde la raíz del repositorio, ejecuta `tools\NievesVulkan.cmd`. El visor abre
Refugio; **E** alterna entre Refugio y Torre, y las flechas izquierda/derecha
giran la cámara. Usa el circuito de dos sectores del benchmark, no los controles
ni el portal con sensor del sandbox original.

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

**Alcance visual:** terreno paginado y nieve/roca con color de los mapas
versionados, modelos y luz local. Es un visor nativo de referencia con color
muestreado por vértice, LOD de distancia en CPU y materiales simplificados.
Quedan pendientes el sombreado PBR por píxel con normales, rugosidad y máscaras
de Nieves, y el control de exploración del sandbox. No comparar FPS entre
renderers como si ambos dibujaran el mismo trabajo.

## Salida del carril

- Cada modo de 21 ciclos emite 42 saltos, dos primeras visitas y dos resúmenes
  con 20 retornos por destino. Los JSONL separan terreno CPU, lectura y
  decodificación, ensamblado, activación y pausas entre cuadros. El marcador
  termina en la presentación Vulkan, no en el escaneo físico del monitor.
- En modo caché, los regresos deben registrar cero páginas y modelos cargados.
  Sin caché, cada salto debe generar 169 páginas incluso si se conservan props.
- Windows, RTX 3060, 1600 × 900: compilación sin WGPU, Clippy nativo sin
  advertencias, 5 pruebas nativas y 21 pruebas del sandbox. La corrida corta con
  validación Vulkan completó los 8 saltos sin mensajes de error de la capa.
  La prueba automática verifica presentación, no paridad visual.

Las corridas nuevas y sus resúmenes se generan en `target/nieves-bench/`. La primera
visita no implica un SSD frío; el sistema operativo puede tener archivos en
caché. El pico de NVIDIA que mide el script corresponde al adaptador completo,
no al consumo aislado de este proceso.


### Medición observada, 2026-12-18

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
