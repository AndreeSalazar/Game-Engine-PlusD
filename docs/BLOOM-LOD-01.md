# Bloom-LOD 0.1 — pirámide ponderada de halo

01/01/2027. Autor Eddi Andreé Salazar Matos.
Base f7b18c2. [Post-LOD](POST-LOD.md), [perfil](COMPOSE-BLOOM-ZERO-01.md).
Experimental y apagado por defecto.

## Contrato
La extracción original usa una contribución HDR RGB multiplicada por
peso y un denominador. Conservar ambos juntos: un píxel oscuro aporta
cero a RGB, pero no necesariamente al denominador. Reducir 2x2 por
área real (sin duplicar el borde impar); el impulso de un píxel brillante
conserva su peso total. La referencia CPU de plusd-lvc/post_lod tiene
una prueba 5x3, hasta 1/4 de resolución, con 15 píxeles contados.
Esto no certifica la apariencia de la reconstrucción reducida.

Núcleo = ocho taps originales en escena HDR. Halo amplio = ocho taps
ponderados de niveles 1/2 y 1/4, interpolados a la huella de pantalla
(8→12 y 24→48 px). No se descartan fuentes por distancia, no se añade
energía de un nivel dos veces. Sólo halo cambia; AO, sombras, niebla,
exposición y animación se conservan.

PLUSD_POST_BLOOM_LOD=1. Raster costero a >720 líneas, nivel 1/4 si
altura >2160. No colisiona con CINE/RVS, caché de radiancia, vidrio,
Nieves o history alias: hace fallback al camino original. Night vision
y vistas diagnósticas conservan su ruta. Bit 30 sólo en push de compose;
ni la luz de mundo ni la escena cambian. Dos slots de muestreo ya
disponibles en raster se usan para la pirámide; propietario SceneFrame,
ciclo de vida por swapchain/fence. Payload limitado a 64 MiB, formatos
capability-gated; sin segundo motor, pool ni nuevo crate.

## Primer examen manual, c252efe candidato
1080p 960×540, cuarto desactivado por huella. SHA
74AD35EF341A577E01708806F434EE02275A59754F7CAE7B0C9E0BA2C33AAF8A.
A/B/B/A, mismo ejecutable, profile, 361 cuadros por pasada:
A1 5.4577 / B1 5.8255 / B2 5.8393 / A2 5.6806 ms de composición total;
regresión media ~4,7%. Dos capturas A/B 120 cuadros con validation y
trazas: 99.8803% por debajo o igual a 2 RGB8, MAE 0.023534, máximo 9.
Sin errores Vulkan observados, cero asignaciones rastreadas pendientes.
Pico de asignaciones del proceso: 290846728→300677128 B (+9830400 B,
9,375 MiB), incremento en heap0; el payload teórico de 8294400 B no
equivale a la asignación real. Las muestras del presupuesto son
estimaciones, no medición de residencia física. Evidencia privada
No incluye/BLOOM-LOD-20270101-110945.
Decisión: no promover el filtrado manual; probar fuente especializada y
sampler lineal sólo en las dos vistas de bloom, previa consulta de formato.

## Segundo candidato hardware (de29bb1)
Shader bloom-prefilter especializado, sampler lineal separado sólo en
bindings de bloom acreditados por consulta de formato. Conserva promedio
de área y recompone suma en el cuarto de resolución. Cuenta
POST_BLOOM recorded_frames para no confundir reserva con ejecución.
SHA 224CBAEEB2F3C265D1A59080273FB6FA7071B36ECE0FD4C921B4A2C635A07C6E.
Compose A1 5.4642 / B1 5.7512 / B2 5.6553 / A2 5.6522 ms,
regresión media ~2,61%. Mejora frente al muestreo manual, pero no frente
a su control A/B. 120 cuadros de pirámide registrada, capturas A/B
1080p con validation: 99.8804% dentro de 2 RGB, MAE 0.032496, max 9.
Pico de asignaciones igual que manual (+9830400 B), cero unfreed.
Errores de compilación inicial de llamada a descriptor corregidos; 103
pruebas backend, Clippy y Release, sin VUID observado.

## Tercer candidato: halo anidado y almacenamiento compacto
Cambiar RGBA32F a RGBA16F consultando COLOR_ATTACHMENT, SAMPLED_IMAGE
y SAMPLED_IMAGE_FILTER_LINEAR. Con HDR finito, el numerador por canal
queda acotado por 1/min(coeficiente de luminancia) y alpha <=1; existe
error de cuantización, no una equivalencia matemática del formato.
Conservar ocho taps originales del núcleo; el halo amplio interpola
entre ocho full y cuatro coarse anidados. Factor 1-blend en full,
2*blend en los cuatro pares, suma total ocho. La aproximación conserva
el peso del estimador, no fuerza igualdad del patrón espacial. Los
emisores completos se extraen antes de bajar resolución.
PLUSD_POST_BLOOM_QA_QUARTER=1 únicamente con validación, entrada fija,
1..120 cuadros, sin UNCAPPED. Fuerza cuarto para verificar recursos y
barreras en 1080p. No es modo comercial ni recomendación artística.

### Evidencia candidato compacto (RTX 3060, 1080p)
Release SHA 98328801F511A483D90AD977F8EE70DA24BA132F0D5FA17EC7E26AE8452881EE.
Mismo binario, recorrido L22, profile 361 cuadros por corrida.
| Variante | Compose ms | Frame p95 ms | Frame p99 ms |
|---|---:|---:|---:|
| A1 | 5.3861 | 16.601 | 16.939 |
| B1 | 5.4431 | 17.177 | 17.553 |
| B2 | 5.5036 | 17.119 | 17.646 |
| A2 | 5.4298 | 16.878 | 17.565 |
Promedio A 5.40795 y B 5.47335 ms: +1.21% en compose, no ganancia.
B1 y B2 registraron 361 cuadros de pirámide cada uno.
Validación M81: A y B 120 cuadros cada uno, B registró los 120.
Imagen B: 99.6718% dentro de 2 RGB8, MAE 0.040039, máximo 16.
Pico asignado Vulkan A 290846728 B, B 295761928 B: +4915200 B
(4.6875 MiB íntegramente heap0 local); payload de 4147200 B
(3.955 MiB). Heap0 pico 165737472 -> 170652672 B; heaps 1 y 2
sin cambio. No es RSS ni residencia física de VRAM.
Todas las asignaciones rastreadas liberadas. Sin errores VUID/SYNC
observados. Q: 480x270 adicional, 16 cuadros de pirámide registrados
antes de ventana 0x0 y reconstrucción (120 cuadros presentados).
No usar su captura final para certificar calidad de cuarto: la ruta
cambió; el pico Q incluye reconstrucción (447232424 B).
38 pruebas LVC, 103 Vulkan (+1 ignorada), Clippy y Release correctos.
1444 cuadros de perfil, 360 presentados bajo validation, 136 de estos
últimos con pirámide A/B/diagnóstico sin atribuir todo Q a la pirámide.
Evidencia privada No incluye/BLOOM-LOD-20270101-110945.
Decisión: opción experimental, apagada por defecto. No se anuncia
aceleración; queda pendiente validar restauración y cuarto sostenido,
presión de memoria, calidad multiescena y temporalidad.