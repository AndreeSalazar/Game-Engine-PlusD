# MASTER CPU P02.4 - presión y admisión RAM/VRAM por heap

31/12/2026. Autor: Eddi Andreé Salazar Matos.
Piloto CPU y ensayo real **separado de FPS**. No asigna memoria ni cambia
la política de VOID WORLD. Integra contrato puro de admisión y CLI de
diagnóstico; consumidor vivo con fuente RAM segura y presupuestos recientes
aún pendiente.

Consume RAM visible/available/privada del proceso, heap size/budget/usage
VK_EXT_memory_budget, tipo compartido/dedicado, época de origen y fecha de
muestra común (máxima antigüedad 2 segundos), demanda RAM+heap.
Entrega margen, veredicto y débito compartido. Dueño:
src/master_cpu/memory.rs, src/bin/plusd-memory-admission.rs y
tools/profiling/plusd-master-memory.ps1. Sin unsafe ni nuevas dependencias.
Elige según el heap de destino, no VRAM nominal ni suma de todos los heaps.
El porcentaje P01 se aplica al presupuesto real, no a la capacidad comercial.
RAM redondea disponibilidad hacia abajo y private hacia arriba en MiB;
reserva 1 GiB disponible y usa techo privado del perfil (4 GiB en este equipo).
Si RAM está presionada, se rechaza trabajo opcional incluso en VRAM dedicada.
Si el heap es compartido, la demanda CPU + heap debita la misma cuota RAM.
Sin muestra fiable, época correcta o heap conocido no se permite ampliación.
Un rechazo de admisión significa que una solicitud no cabe bajo la política,
no que el sistema ya esté en OOM. Margen es estimación, no disponibilidad
física garantizada, y no permite usar cualquier tipo de memoria.

## Ensayo físico
Ryzen 5600X/RTX 3060 12 GB, Windows, AXIOM M01-Vigia-Ceniza privado,
Release a 1920x1080 Raster High, 1800 cuadros completos, salida 0,
17 muestras RAM después de 2 segundos, 211 grupos de after_present de
3 heaps después del warmup, 17 parejas cercanas por timestamp.
Registro separado de P02.3, con trazado intensivo de presupuesto de desarrollo.
No se usó presión artificial ni se midió rendimiento comparativo.

Promedio RAM residente (working set): **251,98 MiB**; RAM privada comprometida:
**436,95 MiB**. No sumar ambas. RAM disponible mínima observada del sistema:
4777,78 MiB. No es pico de toda la campaña ni mínimo recomendado.

Muestra media temporal: disponibilidad 5049769984 bytes, privada
453959680 bytes, margen de política 3840933888 bytes (3663 MiB).
Separación aproximada RAM/heap 25 ms. Usamos hora de creación del CSV como
ancla aproximada del reloj monotónico del trace (no sincronización exacta
por cuadro). Reejecución histórica usa marcas de tiempo relativas a aquella
muestra, no las presenta como recursos disponibles ahora.

| Heap Vulkan | Flags / clase explícita | Tamaño MiB | Presupuesto MiB | Uso estimado MiB | Margen política MiB |
|---|---|---:|---:|---:|---:|
| 0 | DEVICE_LOCAL / discreto | 12115,00 | 11347,00 | 241,73 | 8268,52 |
| 1 | no DEVICE_LOCAL / compartido | 8154,80 | 7491,06 | 21,88 | 5596,42 (además limitado por RAM compartida) |
| 2 | DEVICE_LOCAL / discreto | 214,00 | 192,17 | 21,83 | 112,69 |

La clasificación discreto/compartido emplea el tipo explícito de GPU y flags;
en iGPU todo se trata como compartido, desconocido no concede. Uso del heap
es estimación Vulkan para proceso/heap, no VRAM total de Windows. No sumar
tamaños de los heaps como memoria independiente ni consumir el margen como
reserva. El tamaño reportado de heap 0 es menor a 12 GiB; por eso se aplica
75% de presupuesto según el umbral P01, no 80% por la etiqueta RTX 3060.

**Reejecución de solicitudes hipotéticas (sin asignar):**
- 32 MiB RAM + 128 MiB en heap 0: Admit; heap 1: Admit con débito RAM;
  heap 2: HeapPressure (margen 112,69 MiB).
- 32 MiB RAM + 64 GiB en cualquiera: HeapPressure.
- Misma observación 3000 ms después: StaleOrUnknown en los tres.
Esto prueba por qué una GPU con VRAM de sobra también puede tener un heap
que no admite un lote. La elección de heap real la decide el backend por
memoryTypeBits y propiedades, no el tamaño ni una predicción del host.

Evidencia local: No incluye/MasterMemory/20261231-100958-830
(run.log, ram.csv, heaps.csv, report.json), ejecutable Vulkan Release
SHA 1FC79A6F5D263E6DB1C3F452AF1EDAAB7B4BA7EA46F63129C116865078C84B69;
diagnóstico SHA D331393A73CE65F73DADE86B8DF6DCDE31BC7BBF0E506DB0DF58B3BAF5E3CA23.
Manifiesto y escena con hashes comprobados, runtime oficial intacto.
Primer intento borderless pasó valor incorrecto y se rechazó antes
de iniciar; corregido a ANCHOxALTO según contrato; segundo ensayo válido.

## Comandos
```powershell
cargo test --locked --offline --no-default-features --features vulkan-preview --lib -j 2
cargo clippy --locked --offline --no-default-features --features vulkan-preview --bin plusd-memory-admission -j 2 -- -D warnings
cargo build --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan --release -j 2
cargo build --locked --offline --no-default-features --features vulkan-preview --bin plusd-memory-admission --release -j 2
.\tools\profiling\plusd-master-memory.ps1 -Project <proyecto-aislado> -DeviceType discrete -Resolution 1920x1080 -Frames 1800
```
47/47 pruebas de biblioteca (12 nuevas de memoria). Clippy limpio.
Próximo: consumidor opcional de Loader o atlas, reservas por generación,
frescura real en loop sin polling/trace pesado, evitar duplicar contabilidad
y verificar presión real sin OOM ni cambios a Windows. No activar política
por un ensayo histórico.
