# Atlas Boreal

Visor de terreno invernal procedural de **4.140 × 4.140 km**, alrededor de **17,14 millones de km²**. Las dimensiones describen un cuadrado original comparable en área a Rusia. La geografía se genera con una semilla. [Anuario demográfico de la ONU](https://unstats.un.org/unsd/demographic-social/products/dyb/documents/DYB2024/table03.pdf)

Desde la raíz de PlusD:

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend dx12 -Project 'projects/Test 3D World/Labs/Atlas Boreal'
```

- **WASD** mueve la cámara. **↑/↓** cambia la altura. Clic captura el ratón y **Esc** lo libera.
- **F1** recorre tres puntos de diagnóstico: origen, posición a aproximadamente 1 km y posición remota en X/Z [2.060 km, −2.060 km].
- La consola registra la página central, el origen local, cuántas páginas se generaron y cuántos bytes de geometría subieron desde RAM. También separa los tiempos de construcción, preparación de buffers y activación. El tiempo GPU requiere instrumentación por separado.

## Medir el teletransporte

Esta prueba usa el **sandbox WGPU** del Atlas, no el visor Vulkan nativo (`ash`) de Costa. En modo manual, F1 emite un registro `atlas_jump` por destino después del primer fotograma enviado a presentación. El modo automático usa los mismos destinos y se cierra al terminar:

```powershell
.\tools\plusd.ps1 -Offline -Run -Backend wgpu-vulkan -Project 'projects/Test 3D World/Labs/Atlas Boreal' -AtlasBench 21
```

Para una medición de rendimiento (compilación optimizada, sin mezclarla con la de desarrollo):

```text
cargo run --release --locked --bin sandbox -- --backend vulkan --project "projects/Test 3D World/Labs/Atlas Boreal" --atlas-bench 21 > atlas.jsonl
```

- Usa origen → cerca → lejos → origen. Deja pasar diez fotogramas entre saltos, bloquea los controles y conserva el recorrido y la resolución. No redimensiones ni minimices la ventana.
- `atlas_config` registra semilla, adaptador, resolución, selector de terreno y ciclos. `atlas_jump` guarda coordenadas, distancia real de cada salto y milisegundos desde la solicitud (F1 manual, o transición automática) hasta el retorno de la llamada de presentación del primer fotograma del destino. No mide el instante en que los píxeles llegan al monitor ni separa GPU de compositor.
- `atlas_summary` separa la primera visita a los destinos cerca/lejos del p50 y p95 (rango más próximo) de las repeticiones. El origen ya estaba cargado al arrancar. «Repetida» no garantiza que el terreno siga en caché. Los saltos cerca y lejos tienen puntos de partida distintos; este recorrido no aísla solo el efecto de la distancia.
- Guarda el JSONL con el commit, el perfil de compilación y el equipo. Con 21 ciclos hay una primera visita y 20 repeticiones a cada destino fuera del origen. Para medir primeras visitas varias veces, reinicia el proceso; para comparar hardware, usa la misma resolución, backend y selector.

**Carril:** consume la escena procedural versionada y los saltos del visor. Entrega registros y resúmenes sin modificar el streaming. Lo mantienen `src/atlas_bench.rs`, `src/explore.rs` y el lanzador. Prueba de salida: con dos ciclos deben aparecer seis saltos en orden, dos primeras visitas (cerca y lejos), tres resúmenes y salida con código cero; después se mide en el hardware objetivo.

### Comparar trabajadores de CPU en Windows

El hilo de streaming coordina un grupo persistente de trabajadores. Estos generan únicamente las páginas faltantes en lotes contiguos; el coordinador conserva el orden original al montar la malla. Por debajo de 16 páginas faltantes usa uno (p. ej. un cruce cardinal de 13). La carga inicial, la preparación para portales y la activación gráfica conservan sus rutas. No se fija afinidad: Windows decide en qué núcleo corre cada trabajador.

Por defecto Atlas usa hasta cinco trabajadores: uno menos que los procesadores lógicos disponibles, con mínimo de uno y máximo de cinco. En el Ryzen 5 5600X, cinco dieron la menor latencia en la prueba preliminar. El ajuste explícito admite hasta 32. `PLUSD_ATLAS_WORKERS=1` fuerza el control serial; cualquier valor entre 1 y 32 es un límite, no una promesa de ocupación de todos los núcleos. Desde la raíz:

```powershell
cargo build --release --locked --bin sandbox
if ($LASTEXITCODE -eq 0) {
    $ciclos = 21 # usa 2 para una prueba rápida
    $anterior = $env:PLUSD_ATLAS_WORKERS
    try {
        foreach ($n in 1, 5, 11) {
            $env:PLUSD_ATLAS_WORKERS = "$n"
            & .\target\release\sandbox.exe --backend vulkan --project 'projects/Test 3D World/Labs/Atlas Boreal' --atlas-bench $ciclos > "atlas-$n.jsonl"
            if ($LASTEXITCODE -ne 0) { throw "Falló el benchmark con $n trabajadores" }
        }
    } finally {
        $env:PLUSD_ATLAS_WORKERS = $anterior
    }
}
```

Compara por destino y visita: `workers_used` confirma cuántos trabajadores recibieron lote; `mesh_build_ms` mide generación y montaje; `request_to_present_ms` mide el salto completo. `frame_gap_p95_ms` y `frame_gap_max_ms` separan los intervalos entre presentaciones durante cada salto (CPU, no GPU ni tiempo de pantalla). Usa `frame_gap_count` para interpretar el p95: con pocas muestras mira el máximo, y con cero el valor es nulo. Una opción gana si reduce el tiempo de salto sin empeorar los intervalos entre cuadros.

**Prueba de salida del carril CPU:** `cargo test --locked --bin sandbox worker_counts_produce_identical_meshes` compara vértices bit a bit, índices y LOD de 1, 5 y 11 trabajadores en el origen, un cruce con caché y un salto remoto. La comparación de rendimiento se toma por separado en el equipo objetivo.

## Qué se prueba

| Sistema | Método |
| --- | --- |
| Escala | Límite de movimiento ±2.070 km en cada eje. La escena declara el origen inicial en metros. |
| Precisión | Posición global `f64`, direcciones de página `i64`, vértices y cámara `f32` cerca de un origen local. |
| Residencia | Cuadrícula de 13 × 13 páginas de 32 m. Si se cruza un límite cardinal se conservan 156 y se generan 13. |
| Relieve | Altura determinista y las mismas diagonales para la malla y la consulta de suelo de máxima resolución. LOD y frustum se seleccionan en coordenadas locales. |
| Horizonte | La niebla disimula el borde de la ventana cercana. Las montañas muy lejanas necesitan una representación de resolución más baja. |

El visor proyecta la velocidad horizontal 1,5 s y prepara como máximo una ventana en segundo plano. Conserva la actual hasta recibir el resultado. Al cruzar un borde con el mismo origen local, comparte el buffer de índices, copia en GPU los vértices que siguen vigentes y sube desde RAM solo los vértices nuevos. Cuando cambia el origen local o se salta con F1 a un sector lejano, prepara la ventana completa. La posición mundial permanece en `f64`.

Atlas genera relieve a partir de su semilla. El streaming desde disco queda para sectores con contenido autoral. El [tramo de Nieves](../Nieves/README.md) sirve de referencia para refugios, materiales y vegetación de primer plano.

## Evidencia

- Windows y RTX 3060. El origen presentó 1600 × 900 en DX12. La posición remota presentó a la misma resolución en Vulkan mediante una copia del manifiesto con el origen inicial cambiado.
- La compilación de desarrollo registró aproximadamente 0,99 s y 1,01 s de CPU para preparar y enviar las páginas iniciales, respectivamente. La prueba del workspace verifica que al cruzar un borde cardinal se generan 13 páginas, que los 156 bloques de vértices copiados coinciden con la construcción completa y que el terreno remoto coincide con la consulta de altura.
- En Windows con RTX 3060, 1600 × 900 y build de desarrollo, se cruzó un borde y se regresó en DX12 y Vulkan. Cada cruce subió 339.768 bytes de geometría desde RAM. Un salto frío con F1 preparó 169 páginas y 10.549.656 bytes en segundo plano. La activación en el hilo de ventana tomó 269–414 µs en los cruces cardinales. Los números excluyen el tiempo de ejecución GPU y de pantalla.
