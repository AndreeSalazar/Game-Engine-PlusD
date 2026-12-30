# plusd-loading 0.1.0 — carga predictiva en Rust

Autor: Eddi Andree Salazar Matos. 2026-12-30.

El objetivo es anticipar la carga de sectores sin detener el render ni copiar recursos innecesariamente. Un corredor entre posicion actual y prevista ordena capas urgentes, cruces previstos y precarga; usa un AABB expandido conservador. La distancia exacta de residencia sigue en Costa. No es una prediccion perfecta de la trayectoria.

La politica es un crate Rust independiente, sin dependencias externas ni unsafe. Reserva antes de despachar, limita a cuatro elementos preparados/en vuelo y a 64 MiB de staging estimado (no es limite duro de RAM total). Los tickets distinguen generaciones y una cancelacion conserva su reserva hasta la respuesta. No se reutiliza una respuesta obsoleta. El adaptador decodifica ASH en 1–4 hilos CPU, 2 por defecto, sin llamadas Vulkan; el propietario del render conserva upload, sincronizacion y residencia. Si un elemento urgente no esta preparado, se usa la ruta sincrona existente. No se eliminan las copias CPU→GPU imprescindibles.

## Activacion y evidencia

- Sin variables: ruta sincrona anterior, sin cambio de politica de entrega.
- PLUSD_STREAM_ASYNC=1 habilita el adaptador; PLUSD_LOADING_WORKERS=1..4 ajusta los trabajadores.
- Seis pruebas de politica cubren corredor, prioridad, entrada invalida, limites, tickets obsoletos y desbordamiento.
- El adaptador prueba dos decodificaciones ASH reales, consumo unico, cancelacion/reintento y distancia/material.
- No se afirma mejora de FPS, tiempo de carga ni ausencia de tirones hasta medir un recorrido reproducible; falta C07-L multiescena/frio/caliente y presion de memoria.
- Vulkan nativo sigue siendo el backend; no se requiere RT ni hardware especifico para esta politica.
