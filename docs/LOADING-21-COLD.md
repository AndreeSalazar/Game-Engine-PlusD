# L21 - carga inicial anticipada, sin otro Loader

Fecha: 01/01/2027. Autor del motor: Eddi Andreé Salazar Matos.
Base M81 3858013. Estado: verde local para el modo optativo; falta promoción por defecto y recorrido largo.

## Contrato
En los tres logs de M81 habia 51 fallbacks sincronicos y cero hits.
La auditoria del Runtime oficial en 720p (660 cuadros, 75.80 FPS)
mostro que las 51 cargas fueron todas en la misma posicion inicial:
228628 us de preparacion y 67272 us de subida acumuladas. Eso no demuestra
fallos de precarga durante caminata y no debe usarse para inferir FPS.

L21 usa la cola, presupuesto de 64 MiB y workers existentes de Loader.
Con PLUSD_STREAM_ASYNC=1 y PLUSD_LOADING_COLD_PIPELINE=1 inicia una
preparacion por posicion inicial del actor (aproximacion a la camara) antes de crear Present.
En la primera pasada world_walk vuelve a consultar resultados y abastece
trabajadores mientras el propietario Vulkan conserva el orden de carga.
No retrasa la presentacion esperando un worker, no relaja validaciones
ni cambia el radio fisico, ni carga especulativa en el carril inicial.
La ruta sin datos listos conserva el fallback sincronico. No cambia
la politica de LVC ni activa el candidato con solo PLUSD_STREAM_ASYNC.
Se excluye el piloto LVC y la camara de inspeccion no world_walk.
No requiere un crate, pool, libreria, shader o API adicional.

## Prueba de salida
- cargo test --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan
- cargo clippy --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan -- -D warnings
- python tools/validation/loading_cold.py EXE PROYECTO_LOCAL DIRECTORIO_NUEVO
- Mismo ejecutable Release, A/B/B/A 720p, 120 cuadros por corrida,
  2 workers, validacion Vulkan y copia independiente de proyecto.
  Comparar IDs de carga por orden, hits, tiempo de preparacion/subida,
  presupuesto y tiempo de proceso. La suma de preparacion en hilo de
  render no equivale al trabajo acumulado de CPU o al tiempo de cuadro.
- Mantener modo optativo si el beneficio no es repetible.
- Proximo examen: sectores efectivamente cruzados en trayectoria
  movil; correlacion por cuadro, GPU pasa/espera, RAM, VRAM y p95/p99.
  No activar nuevos detalles antes de observar el cuello de botella.


## Evidencia 01/01/2027 - RTX 3060, Release M81+L21
SHA256 del binario de laboratorio: DE3011C4FEC9678654EC89D5D7E507EA39EA14755BB4B48460B703765A0B4C33.

| Modo | Hits iniciales | Preparacion en hilo render us | Upload us | Pico estimado staging B |
|---|---:|---:|---:|---:|
| A1 | 0/51 | 228626 | 75064 | 6990664 |
| B1 | 49/51 | 3262 | 83445 | 13723792 |
| B2 | 51/51 | 576 | 85597 | 13723792 |
| A2 | 0/51 | 44385 | 73975 | 6990664 |

Los cuatro registros tienen los mismos 51 IDs en el mismo orden.
A1 tuvo un arranque de 34.91 s, no comparable con arranque caliente.
A2 3.189 s; B1 3.151 s; B2 2.526 s. No atribuir la diferencia al
candidato sin aislar cache de driver y SSD. La mejora comprobada
es menor trabajo sincronico de decodificacion, a cambio de unos 6.42 MiB
adicionales de pico estimado de staging. El limite de 64 MiB se respeta.
El candidato desconectado reproduce la ruta anterior.
Capturas A/B separadas, 120 cuadros, 99.77539% pixeles exactos y
100% dentro de 1 RGB8, max 1, MAE 0.0007574.
A 1080p 120 cuadros: 50/51 hits; 46.90 FPS en esta muestra instrumentada,
no una afirmacion de FPS comercial. 840 cuadros Vulkan totales en
7 ejecuciones; cero VUID/SYNC-HAZARD/Validation Error observados.
243 pruebas del binario, Clippy -D warnings y Release correctos.
SUPER GRAFO: 56 archivos y 55 dependencias del host coast, sin ciclos
en ese alcance; aviso de cache local 183, no garantia global.

Evidencia privada: No incluye/L21-Loader-20270101-102549. Son pruebas
independientes, no se distribuyen assets ni se sustituye Runtime oficial.
