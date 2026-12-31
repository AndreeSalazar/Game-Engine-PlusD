# MASTER CPU P02.3 - conexión real de telemetría Vulkan

31/12/2026. Autor: Eddi Andreé Salazar Matos. Candidato optativo de diagnóstico.
Consume la preparación CPU de la sesión, espera de fence ya instrumentada,
intervalo entre comienzos de redraw y timestamps de pases Vulkan de la
**anterior** presentación. Entrega ventanas de 120 cuadros correlacionadas
al host (P02.2). No añade comandos GPU, consultas nuevas ni esperas de fences:
reutiliza GpuTimer y Probe de frame_pacing. No toca shaders, GameLogic,
recursos oficiales, driver, FPS cap ni admisión de tareas. Fuente CPU:
wall time desde inicio de redraw hasta preparación, menos espera de fence
medida; no es todo el CPU crítico ni tiempo de CPU acumulado. GPU: suma de
intervalos de pases existentes, no presentación ni latencia de entrada.
No sumar CPU y GPU: pueden solaparse. Causa queda Unknown y headroom false
hasta correlacionar memoria/causa; nunca cambia cuotas de producción.

Dueño: src/lib.rs (contratos host), src/vulkan/master_telemetry.rs,
src/bin/plusd-vulkan.rs y tools/profiling/plusd-master-telemetry.ps1.
Por qué: distinguir tiempos de cuadro y costes de preparación/render
sin usar porcentaje global como sustituto. Salida: pruebas, banco real y
control con/sin telemetría, sin sustituir runtime. Disponible solo cuando
PLUSD_MASTER_TELEMETRY=1 y modo uncapped profile válido, sesión de terreno,
>=241 cuadros, sin captura; objetivo 30–240 Hz separado del cap. 120 cuadros
de calentamiento (IDs 0–119), el GPU previo se consume al terminar siguiente
present y el intervalo termina en el comienzo de su redraw. Al redimensionar,
minimizar, OutOfDate o hueco se descarta la ventana/pending; no se inventa
GPU si la consulta no está disponible.

## Examen físico de diagnóstico A/B/A
Ryzen 5600X / RTX 3060, Windows, Release, AXIOM M01-Vigia-Ceniza privado,
1280x720, Raster High, sin cap, perfil de timestamps GPU, 361 cuadros por
pasada, 120 calentamiento y 240 intervalos. Mismo SHA binario
1FC79A6F5D263E6DB1C3F452AF1EDAAB7B4BA7EA46F63129C116865078C84B69 y hashes
del manifiesto/escena comprobados en las tres pasadas. No se usó modo
measure, por lo tanto los FPS de profile no se certifican como FPS del juego.

| Variante | FPS instrumentados | p50 ms | p95 ms | p99 ms | >16,67 ms |
|---|---:|---:|---:|---:|---:|
| A1 apagado | 186,53 | 4,431 | 14,210 | 14,923 | 0 |
| B activado | 187,38 | 4,464 | 12,921 | 14,380 | 1 |
| A2 apagado | 172,06 | 4,747 | 14,272 | 14,753 | 0 |

| Ventana B (IDs) | CPU preparar p95 ms | GPU pases p95 ms | cuadro p95 ms | cuadro p99 ms | tardíos |
|---|---:|---:|---:|---:|---:|
| 120–239 | 6,155 | 4,694 | 12,982 | 14,098 | 0 |
| 240–359 | 6,067 | 4,492 | 12,897 | 16,338 | 1 |

Dos ventanas completas y consecutivas de 120; GPU y CPU presentes en ambas.
No se aprecia penalización grande en este ensayo breve, aunque hubo un cuadro
tardío con B y variación A1/A2; no prueba mejora de FPS ni overhead cero.
Causa desconocida por diseño; no concluir cuello de botella a partir de
percentiles separados. Evidencia: No incluye/MasterTelemetry/20261231-100343-015
(A1/B/A2 logs y report.json). Profile no habilita validation; no se afirma
certificación Vulkan de esta corrida. Debug falló al iniciar AXIOM con
stack overflow 0xC00000FD tanto activado como apagado (mismo binario);
logs de control bajo No incluye/MASTER-CPU-P01/Host-20261231-100030.
No se atribuye la causa a la telemetría ni se cambia tamaño de stack a ciegas;
Release terminó las tres pasadas con exit 0. Debug queda abierto.

## Pruebas reproducibles
```powershell
cargo check --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan -j 2
cargo clippy --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan -j 2 -- -D warnings
cargo test --locked --offline --no-default-features --features vulkan-preview --lib --bin plusd-vulkan -j 2 -- --test-threads=2
cargo build --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan --release -j 2
.\tools\profiling\plusd-master-telemetry.ps1 -Project <proyecto-aislado> -Resolution 1280x720 -TargetHz 60
```
Check, Clippy y estructura OK; 35/35 biblioteca, 199/199 binario (incluye
5 pruebas nuevas: emparejamiento, invalidación/reset, hueco, GPU ausente,
objetivo inválido). No duplicar el conteo del diagnóstico CLI (47 pruebas,
35 de ellas las mismas). Próximos: fuente de presión RAM/heap fresca, evidencia
causal, P02 1080p extendido, consumidor E02 atlas/Loader sin pools duplicados,
A/B/A por carga real y certificación externa. Runtime oficial no modificado.
