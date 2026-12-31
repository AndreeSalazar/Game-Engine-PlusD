# Loader L08.2: contratos tipados, costes y lector PCM por bloques

31/12/2026. Autor: Eddi Andreé Salazar Matos. Piloto CPU, sin activar
streaming de nuevos tipos en VOID WORLD. Continuación de L08.1.
Consume metadata del archivo/ruta validada y cabecera limitada; entrega
tamaño fuente, payload CPU, payload GPU conocido, alcance de estimación
y reserva candidata si hay contrato existente. Dueño plusd-loading
(payload.rs, assets.rs), host asset_plan y diagnósticos. Sin dependencias
nuevas, unsafe ni lectura indiscriminada de cuerpos. No se afirma que
cabecera válida certifique todo el asset; el decoder valida contenido.

## Tipos y límites
- ASH1/ASH2: cabecera de 12 bytes, 1..1M vértices, índices múltiplos de
  tres y <=3M, longitud exacta; CPU 36/48 bytes por vértice + índices,
  GPU packed 68 bytes/vértice + índices; estimación existente de reserva
  ash_reservation (3*source + 64KiB). No incluye mallas adicionales del juego.
- Atlas de personaje raw: solo sufijos autorizados .color.rgba/.surface.rgba,
  contrato 2048 RGBA8, 6 mips, tamaño exacto. PNG: firma, IHDR, CRC, dimensiones
  1..4096, campos y máximo fuente 32MiB; RGBA8 base w*h*4. No estima
  workspace interno/VRAM real ni verifica IDAT aquí.
- WAV PCM16 mono/estéreo: RIFF de longitud exacta, <=32MiB, hasta 4096
  headers de chunks; fmt/data únicos, alineación y padding, byte rate.
  Stereo f32 salida frames*8; reserva candidata fuente+salida (sin allocator).
  Lector por bloques de hasta 4096 frames, buffer suministrado por dueño,
  sin copiar el archivo completo, sin reproducción.
- VZR1: dimensiones y longitud exactas, <=4MB, cálculo del **mínimo**
  de skin y caché CPU por vértice, 4 clips. No conoce anclas ragdoll
  ni expansiones de shell; bloquea NeedsContext. No estima GPU a partir
  de las poses CPU.
- Actor words locomocion: cabecera de 9 palabras y límites del renderer,
  cálculo mínimo de matrices y peso; tamaño de words y payload GPU iguales
  a bytes fuente. Tail PAC/idle y huesos completos quedan para decoder.
- PLSDIR01: cabezales y longitudes de clips, bounded seek; mínimo TRS
  y tiempos duplicados, no reserva porque falta memoria de estructuras.
- Manifiestos/bundles metadata-only; GLB mixto y formatos no reconocidos
  abstención explícita. Validar revisión/generación antes de reutilizar.
- Olas propuestas topológicas: 32MiB fuente, 64MiB CPU (max payload y
  reserva candidata), 64MiB GPU, 4 entradas. Dependientes de coste
  desconocido/insuficiente se bloquean, no se declaran cargados.
  No representa presupuesto vivo, alineación de driver ni residencia final.

## Evidencia de cuatro proyectos locales (--plan-asset-costs)
CLI anterior --plan-assets v1 intacta: oráculo comparó todos sus campos
con v2, salvo schema y nueva sección. Ninguna ventana/GPU/reproducción.

| Banco | Nodos | Fuente bytes | CPU conocido o mínimo bytes | GPU payload conocido bytes | Olas | Bloqueados |
|---|---:|---:|---:|---:|---:|---:|
| AXIOM M01 | 28 | 13.862.926 | 86.580.444 | 4.163.260 | 8 | 11 |
| Encuentro | 13 | 46.692.758 | 61.547.748 | 46.839.652 | 7 | 4 |
| S17 | 10 | 5.641.639 | 5.635.464 | 7.785.096 | 6 | 0 |
| Zona Cero | 9 | 2.593.887 | 2.587.472 | 4.501.008 | 7 | 0 |

AXIOM VZR1 Corredor: 374.416 B fuente -> mínimo 15.375.360 B CPU
(14,66 MiB, 41,1x). Variantes 20.539.904/21.840.896/20.490.624 B mínimos.
No confundir suma de payloads de proyecto con working set del proceso.
En AXIOM quedan abstenciones Sobremesa-Aura.pulso y M01-Etologia.glb;
VZR1 de los 4 modelos espera contexto de shell/anclas; bundles quedan
bloqueados por dependencias. Un PNG 4096x4096 tiene 64MiB RGBA8 aun si su
archivo cabe en 32MiB; el oráculo unitario bloquea propuestas si exceden
cualquier presupuesto. No degradar ni descartar un asset porque abstiene.

## L08.3 piloto: decodificación de audio por bloques (sin mixer)
Cuatro WAV reales de AXIOM, 715.680 frames a 48kHz y 5.725.440 B
payload stereo f32 total. 257 y 4096 frames/bloque; 8 cotejos contra
oráculo Python PCM16 independiente, mismos hashes de float32.
Memoria de buffers de trabajo explícitos por lectura: 2570–3084 bytes
con 257 frames y 40–48 KiB con 4096. No representa RAM total.
Voice: 2.304.000 B salida entera, 40 KiB buffers para bloques de 4096.
Lector no reproduce ni escribe audio; fuente autorizada intacta.
Siguiente: cola de audio y prebuffer suficientes, VFX/imagen por bloques,
ejecución de grafo y persistencia. No usar el lector desde callback de
audio bloqueante: I/O debe permanecer en worker. Mantener calidad y ritmo.

## Ley de Linterna Vectorial + Loader (dirección Eddi)
Complemento siguiente: priorizar assets físicamente necesarios y efectos
visuales dominantes al frente, por frustum, radio y tamaño proyectado;
precargar corredor y giro futuro; mantener proxies bajos en laterales/detrás
si aportan a reflejos, sonido o interacción; bajar detalle fuera de vista
solo tras histéresis. Colisión, eventos y estado lejano no dependen de cámara.
Preparar no es activar: reserva/revisión/generación, readiness y fence antes
de promocionar; si no llega alta calidad, conservar proxy de baja calidad
sin bloqueo del render. La elección LOD requiere variantes reales, no
declarar LOD para una malla que solo existe en una calidad.

Evidencia local No incluye/LoaderCosts/20261231-102934-244/summary.json
SHA C0712C87A8A5D67C057D393F1F3AE51028C984C76DEB6051C43536855D05EDF0;
PCM-20261231-103047-376/summary.json SHA
63DE7A8DBB5423CD9CA18764A5C8DF592B84374BE700AC4987DDF7747767E530.
33/33 Loader (16 nuevas), 47/47 biblioteca host, 202/202 binario,
Clippy limpio en crate, binario Vulkan y PCM exam, estructura OK.

Comandos: cargo test -p plusd-loading --locked --offline; build Release
de plusd-vulkan y plusd-loader-pcm-exam con vulkan-preview; herramientas
tools/validation/loading_asset_costs.py y loading_pcm_blocks.py.
Runtime oficial intacto.


Continuación: [L08.V1 Linterna Vectorial y precarga física comprobada](LOADING-09-VECTORIAL.md). Variantes LOD y promoción conjunta pendientes.
