# Loader L08.1 / MASTER E02 - primer consumidor de cuotas CPU

31/12/2026. Autor: Eddi Andreé Salazar Matos.
Consume perfil CPU y cuota de nuevos trabajos; entrega admisión acotada
sobre el **mismo pool de Loader**, tickets/estados existentes y registro
de configuración; no añade un pool por subsistema, no cambia las posiciones
de activación física ni la lógica GameLogic. Dueño:
crates/plusd-loading/src/lib.rs y src/vulkan/coast/streaming.rs.
Host usa su contrato game_plusd::profile. Sin dependencia nueva ni unsafe.
Objetivo: aprovechar el margen CPU solo donde convenga, sin perder
reservas, assets preparados, geometría o continuidad del juego.

## Reglas implementadas
- Presupuesto físico de 64 MiB CPU staging, 4 slots, pool configurado hasta
  4 workers. Nueva cuota efectiva puede bajar a cero sin liberar reservas
  comprometidas ni cambiar la propiedad de un ticket.
- Reducción/recuperación no crean threads ni cambian la generación; tickets
  existentes terminan y se contabilizan hasta acknowledge/take.
- Reserva que excede cuota temporal queda diferida; NO entra a failures.
  No evictar datos preparados si la solicitud no cabe siquiera sola.
- Cuota RAM cero evita también nueva pre-residencia especulativa GPU por
  gpu_candidate; no retira recursos ya residentes ni en vuelo. El fallback
  síncrono obligatorio de sector se conserva, no se oculta geometría.
- Opt-in PLUSD_STREAM_ASYNC=1 + PLUSD_LOADING_MASTER=1. Topología lógica
  visible al proceso; núcleos físicos solo si se suministra explícitamente
  PLUSD_LOADING_MASTER_PHYSICAL, para hardware homogéneo conocido.
  Perfil estándar, sin suponer SMT=núcleo real. Sin pista sigue conservador.
- Default de Loader: máximo **2** workers (también con MASTER). Se puede
  pedir PLUSD_LOADING_WORKERS=4 explícitamente, limitado por perfil y 4 slots.
  Con 1–2 lógicos y perfil serial no admite trabajo opcional; el dueño de
  canales queda dormido y el fallback obligatorio sigue disponible.
- MASTER CPU aún NO aplica automáticamente RAM/VRAM en vivo, ni se cambia
  temporalmente el cupo a partir de una muestra histórica. Existing guardian
  de heap Vulkan y límites de Loader siguen activos; se probó reducción
  e incremento de cuota con fixture CPU, faltan fuente viva y control integrado.

## Ensayo físico A/B/B/A
Ryzen 5600X (6C/12T explícito y disponibilidad verificada), RTX 3060,
Vulkan Release, 1280x720 Standard, cap60, 360 cuadros/carrera.
Fixture existente de 28 capas ASH, 24 cruces, 19 simultáneos; mismos
hashes escena/binario por las cuatro pasadas. Misma política GPU burst
64 MiB, ninguna saturación artificial ni copia/pérdida de geometría.
A = 2 workers existentes. B = MASTER con 4 explícitos por perfil.
239 intervalos después del warmup, medición de cadencia con cap y
diagnóstico: no es FPS máximo ni prueba de otro hardware.

| Carrera | Workers | p95 ms | p99 ms | max ms | reserva CPU pico MiB | hits simultáneos |
|---|---:|---:|---:|---:|---:|---:|
| A1 | 2 | 17,261 | 17,396 | 17,956 | 18,10 | 19/19 |
| B1 | 4 | 17,219 | 17,357 | 18,797 | 26,85 | 19/19 |
| B2 | 4 | 17,240 | 17,372 | 17,402 | 26,85 | 19/19 |
| A2 | 2 | 17,219 | 17,346 | 17,534 | 18,10 | 19/19 |

Todas: 28 solicitudes, 24 posiciones idénticas, burst_prepare_us=0,
burst_upload_us=0 en activación, payload GPU pico 65.388.048 bytes
(~62,36 MiB). Diferencias de cadencia pequeñas e inconsistentes; 4 workers
aumentan reserva CPU pico ~48,3% sin demostrar ventaja. Mantener 2 como
default, 4 solo optativo por banco específico.

Recompilación final C con la decisión adoptada, MASTER habilitado, 2
workers automáticamente, 19/19, 24 cruces, mismas reservas y solicitudes,
p95 17,238 ms, p99 17,318 ms, max17,344 ms; 239 intervalos fuera de meta
estricta 16,67 ms con cap60. No declarar 60 FPS sostenidos certificados,
aunque el Loader adelantó los 19 sectores. Sin instalar runtime oficial.

Evidencia lab No incluye/LoaderMaster/20261231-101826-576/results.json
SHA256 5C6D5148A559AB3605F3BE99055FDF337D2E5BAA3B9A9F58575A00FAB63B79CB;
confirmación Default-20261231-102030-412/results.json. A/B/B/A usa primer
candidato con 4 iniciales cuando se da pista física; script final reproduce
el mismo límite mediante PLUSD_LOADING_WORKERS=4. C verifica build final.

Pruebas: 17/17 crate plusd-loading (2 nuevas), 8/8 host streaming
(3 nuevas), Clippy estricto. Verificación completa del host 47 biblioteca +
202 binario, estructura. Sin cambios en shaders ni contenido.
Para reproducir, build Release con cargo --locked --offline,
```powershell
python tools/validation/loading_master_workers.py . target/release/plusd-vulkan.exe <fixture-corredor-28> '<directorio-nuevo>' 6
```
--default-only ejecuta C en un directorio nuevo.

## Qué falta realmente del Loader (orden de trabajo)
1. L08.2: contrato por tipo, validar metadata/cabecera y límites de salida
   descomprimida (geometría/PNG/texturas/animación/WAV), no usar bytes fuente
   como reserva RAM o GPU. Bloqueo explícito para tipos no soportados.
2. L08.3: preparación por bloques de texturas y audio, reutilizar memoria;
   garantizar no bloquear render ni mixer y validar formatos.
3. L08.4: ejecución topológica real del grafo, prioridad Boot/Near/Deferred,
   una entrada por recurso compartido y dependencias preparadas.
4. L08.5: cache por revisión del contenido y generación, invalidación de
   tamaño/huella y cancelación antes/después de cada bloque.
5. E02/P02: inyectar fuente viva de RAM y heap seleccionado, aplicar cuota
   actualizada sin doble contabilización ni reservas artificiales.
6. L09.1: activación atómica de zonas, fallback/pausa explícita si faltan
   dependencias, teletransporte y vuelta sin duplicar recursos.
7. L09.2: persistencia de zona/estado por identidad, evacuación segura
   al fence y recuperación de errores/archivos inválidos.
8. L10.1: presión real y presupuestos pequeños, 4C/8GB e iGPU/AMD cuando
   disponibles; medir I/O, RAM/VRAM, cola, p95/p99 y equivalencia.
9. L10.2: ruta extensa fría/caliente a 1080p; no tomar microbench por campaña.
10. L10.3: packaging/activos compartidos y pruebas externas; objetivo
    16,67 ms por cuadro sin prometer cero carga ante cualquier hardware.

El grafo L08 anterior y la precarga geométrica existen; estos pasos
faltantes no están certificados. Continuar por contrato de salida y tipos,
sin saltar al número de workers como supuesto atajo.


Continuación: [L08.2 contratos por tipo y piloto PCM por bloques](LOADING-08-PAYLOADS.md). Prioridad próxima: Linterna Vectorial como complemento de admisión.
