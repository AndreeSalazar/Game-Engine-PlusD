# Roadmap de cierre — PlusD / motor reutilizable

31/12/2026, versión 0.1. El objetivo de la alfa avanzada es una vertical
slice jugable original, no acumular técnicas ni alcanzar 100% de CPU.
El motor ofrece mecanismos; cada juego decide reglas y contenidos.
Conservar el runtime aprobado mientras se ensayan candidatos. Historial H0-H7,
CINE, L01-L10, NASM N01-N12, y MCPU01-32 permanece vigente.

[Matriz de 80 requisitos de madurez y rendimiento](MATRIZ-MADUREZ-PLUSD.md) y [ventanas P02.2](MASTER-CPU-TELEMETRIA-P02.md) con [P02.3 real](MASTER-CPU-TELEMETRIA-P03.md) y [P02.4 RAM/heaps](MASTER-CPU-MEMORIA-P04.md). [Loader L08.1 / E02](LOADING-07-MASTER-CPU.md).

## Carriles y orden (sin duplicar hitos existentes)

| Prioridad | Identificador / dueño | Entrega y puerta de salida | Situación |
|---|---|---|---|
| 1 | E01 / host, MASTER CPU | clasificador puro P01, medición P02 de RAM/VRAM por ámbito y CPU por hilo, tiempos CPU/GPU p95/p99, fallback | [P01 verificado en laboratorio](MASTER-CPU-P01.md); 1.800 cuadros AXIOM medidos; integración y P02 completos pendientes |
| 2 | E02 / composición de trabajos | pool compartido acotado, cuotas por plazo y prioridad, cancelación/generación; pruebas deterministas 1/N workers | [piloto CPU probado](MASTER-CPU-DESPACHO-01.md); sin activar en runtime |
| 3 | E03 / plusd-game y visibility | interfaz genérica de niveles de simulación S0–S4; grupos persistentes y promociones sin pérdida de estado | [S0-S4 piloto CPU y banco sintético](MASTER-CPU-DESPACHO-01.md); persistencia y consumidor real pendientes |
| 4 | E04 / plusd-animation + host | transición TRS y capas, sockets, clips, consumidor Vulkan sin regresión; M35 A/B/A y M36 intacto | M34 banco y M36 verificados; M35 candidato separado |
| 5 | E05 / plusd-loading | L08 tipos de asset, RAM/caché y subida con fence; L09 cambio de sector/entrada y salida; L10 presión y teletransporte | L01–L07 pilotos, L08 parcial |
| 6 | E06 / backend Vulkan | H1/H3 coherencia materiales, reflejos, partículas y temporal; medición y optimización por pase; RT selectivo opcional | raster funcional, pruebas CINE globales abiertas |
| 7 | E07 / QA multiplataforma | tres repeticiones y sesión ≥30 min, p95/p99/carga, Vulkan sin VUID; CPU 4/6/8+, AMD/iGPU, baja VRAM | banco RTX 3060 local; hardware ajeno pendiente |
| 8 | E08 / contrato de distribución | manifiesto exportable, runtime separado, paquetes limpios y compatibilidad; sin exigir assets del juego | pendiente de vertical slice |

E01 → E02 → E03 es una cadena de datos, no un requisito para que el equipo
artístico continúe. E04/E05/E06 tienen sus propios bancos y pueden progresar
sin tocar el mismo recurso o build. Probar E07 por etapa, no únicamente al
final. No alterar códigos de historia ni perfiles de balance del juego
en las reglas del motor; el consumidor provee estado y prioridades.

## Contratos genéricos publicados por PlusD

- Entrada del host: capacidades, tiempos y memoria; entrega límites y
  razones del perfil. GameLogic no decide cuánto hardware reservar.
- Juego: identificadores, posición, urgencia, consecuencias, estado y
  demanda de eventos. Motor: consulta, planificación, interpolación y
  representación. No deducir reglas de la narrativa por visibilidad.
- Animación: clip(s), peso, fase, sockets, transición y eventos de pose.
  Motor no selecciona la personalidad de un personaje ni su arma.
- Loader: rutas/IDs de recursos, generaciones y plazo de disponibilidad.
  El director narrativo decide cuándo se necesita cada zona.
- Física/audio/VFX: contratos acotados y resultados verificables; no
  acoplar sistemas genéricos a criaturas o protagonistas concretos.
- Backend: solo interpreta recursos GPU, render pasa, sincronización,
  fallback y perfiles; no duplica GameLogic. Vulkan nativo principal.

## Ley de promoción

Cada etapa requiere código con consumidor, pruebas unitarias, estructura,
Clippy, banco real y evidencia local si aplica. No promover por un número
de FPS ni porque existe un documento; no modificar runtime oficial mientras
el usuario juega o si el candidato tiene regresión. El margen CPU se dedica
a tareas con valor observable, no a ocupar todos los hilos deliberadamente.
P01 cuenta con diagnóstico y pruebas puras; E02/E03 con un banco CPU aislado. El siguiente paso es P02 (captura fresca) y el consumidor real en un carril separado.
