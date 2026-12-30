# L07 — guardian de presupuesto Vulkan y reentrada (2026-12-30)

Nueva regla para especulacion de GPU: consultar VK_EXT_memory_budget antes de admitir la malla. Usa el menor margen de los heaps con tipo HOST_VISIBLE+HOST_COHERENT (conservador, no seleccion exacta de memoria), reserva min(1/8 presupuesto,64 MiB), descuenta 1 MiB y divide margen por dos; limite adicional 8 MiB por asset. Sin extension/lectura valida o margen suficiente, conserva la malla en staging CPU y sigue la ruta obligatoria. PLUSD_LOADING_GPU_CAP_MIB=0 reduce artificialmente el limite de especulacion a cero; nunca aumenta margen real. No se fuerza agotamiento de VRAM, no es un limite duro de memoria ni predice OOM.

Al alejarse de un cruce que ya solo es especulativo se revoca la residencia oculta y no se relee mientras sigue especulativo. Los objetos activos mantienen su umbral e histeresis de 16m. Retiro con fence existente; no se libera un buffer en vuelo.

## Examen C07-L04
Dos recorridos de 1300 cuadros, RTX 3060, doce paneles ASH2, ida/reversa/reentrada. A normal: 18 pre-residencias, 16/16 activaciones, dos revocadas antes de entrar (IDs 10/11). B cap cero: 0 pre-residencias, 16/16 hits CPU, 14 avisos de denegacion (no uno por intento). Todas las posiciones e IDs de activacion coinciden EXACTAMENTE. Seis sectores reaparecen tras descarga. Margen conservador minimo admitido 131,949,056 B. 987 filas de budget por corrida, 1974 en total (3 heaps por muestra), cero usage>budget; uso de heap0 max167,755,776 B, heap1 22,937,600 B, heap2 37,359,616 B (estimacion driver por proceso, no VRAM total del equipo). 8+6 retiros cotejados con el epoch completado, sin retiros pendientes. 3919+3915 eventos de fence. Ningun benchmark de GT 1030 ni presion fisica. Tiempo wall de ~22.7/22.5s con instrumentacion, no benchmark FPS.

Resultados No incluye/Loading-04/Stress/results.json SHA256 C9B4711D7ECAE1B1C7EF947A33114189522FF981DF6977F2F25579FC40E67AF1.
normal-budget.csv D03676C34787CE758B47BAC1BE0CDABF50E00253785239F0B567865814EFA995
cap0-budget.csv 7CF084F08808BE42410EEFF57C306239BD741B42EA1C63EA2B1DD8F9226FE9FD
normal-fence.csv 0E6B9E00665AB8E33AF2222641B942B9A6B6CBDB44FA01182BF4A59E30A95BB6
cap0-fence.csv 6A0312B5C664F549AFC8256D669BE15194FC8CA0FEEB0969C88A75A90B4D9C75
Harness tools/validation/loading_stress.py.
L07 piloto verde; rutas optativas hasta examenes multiescena. L08 otros tipos de assets, L09 transiciones, L10 EXTREME LOAD siguen abiertos.