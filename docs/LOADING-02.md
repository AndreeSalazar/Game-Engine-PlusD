# plusd-loading 0.2 — prioridad y examen C07-L02 (2026-12-30)

Ley: preparar antes de necesitar, transferir solo lo necesario y no saturar el hardware por anticipar demasiado.

- L01 corredor predictivo: aprobado en politica y recorrido controlado.
- L02 trabajadores Rust: preparado en paralelo, upload en propietario Vulkan.
- L03 staging CPU: reservas, cancelacion con acuse, tickets de generacion.
- L04 prioridad: un cruce previsto desplaza especulacion menos urgente.
- L05 relectura: una victima especulativa no se vuelve a solicitar hasta que cambie su clase o salga del corredor.
- L06 upload Vulkan gradual: pendiente; limite por cuadro, visibilidad y fences.
- L07 residencia GPU: pendiente; presupuesto real por heap, expulsion y retorno.
- L08 texturas, sonido y animacion: pendiente de integracion por prioridades.
- L09 transicion y teletransporte: pendiente de examenes multiescena.
- L10 EXTREME LOAD: pendientes SSD frio/caliente, presion de RAM/VRAM, GT 1030 2 GB y hardware objetivo.

Resultados de un banco procedural de 10 paneles ASH2 y actor real del laboratorio, RTX 3060, 1280x720, 60 FPS limitados. A/B/B/A, 360 cuadros cada uno, seis sectores cruzados por recorrido. A y B cargaron exactamente en las mismas posiciones. 12/12 aciertos de precarga B; 4 desplazamientos por recorrido; solicitudes 14 -> 10 sin perder aciertos. Media del hilo render para obtener malla: 2155.67 -> 31.50 us (-98.54%). Upload aun 2–3 ms por sector. Pico estimado staging 18,983,816 bytes de 67,108,864. P95 de intervalo A 17.212/17.233 ms; B 17.204/17.200 ms. No se afirma ahorro de FPS global. La primera ejecucion tardo >30s, siguientes ~6.53s incluyendo 360 cuadros; causas de arranque/cache no aisladas.

Evidencia: No incluye/Loading-02/AB3/results.json SHA256 D52D23A91000854CA06BF409B7FACF43458B49CD9F17AFA8FBFD3015472AA50E. Proyecto de prueba inalterado antes/despues (manifest 212918d9046bf01d4df29b7d952ff3d3fabb92490f7aaa94b31adf703f418bcf). 177 pruebas de app y seis de politica; Clippy estricto. Harness tools/validation/loading_corridor.py. C07-L global sigue pendiente; ruta optativa.