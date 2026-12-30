# PlusD - estado de madurez y objetivos de hardware (2026-12-29)

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
Autor y direccion: Eddi Andree Salazar Matos. Laboratorio GI-Adaptativo-01.
No es una certificacion de beta, ni requisitos comerciales de VOID WORLD.

## Semaforo por alcance
VERDE LOCAL = demostrado en pruebas concretas, no necesariamente promovido.
AMARILLO = implementado parcialmente o falta examen de calidad/rendimiento.
PENDIENTE = objetivo sin evidencia suficiente; no prometer.

| Sistema | Estado | Evidencia / cierre pendiente |
|---|---|---|
| LV-GPU 0.1-0.5 | Verde local | Contrato residente, argumentos indirectos, memoria de decisiones, compactacion y jerarquia. C06 global pendiente. |
| LV-GPU 0.6-0.7.1 | Verde local | Oclusion certificada y grafo incremental; ~75% indices evitados en banco ocluido; no equivale a FPS global. Faltan dependencias por consumidor, vidrio, fractura jugable. |
| Perfiles raster/hibrido y NW | Verde local | Perfiles y vision nocturna validados en RTX 3060; revisar juego completo. |
| Inventario VRAM | Verde local | 160.10-213.58 MiB de pico DEVICE_LOCAL trazado en 4 bancos, no memoria total del dispositivo/proceso. |
| Historia por referencia A->C | Verde local / amarillo global | Alias de HDR y geometria: 240 copias omitidas en 120 cuadros; 0 imagenes adicionales. Nuevo modo2 comparte pipeline; C02 local pasa; C03 local con reloj fijo pasa 72/72 pares RGB exactos (49926fe), C03 global no. |
| Luces adaptativas, probe masks, sombras, rebote | Amarillo | Candidatos medidos; algunos sin ganancia. Seleccionar mediante C01/C02/C03/C06, no acumular cambios sin aislar. |
| CPU/GPU y memoria residente | Amarillo | GPU decide listas indirectas; CPU sigue preparando, enviando y sincronizando Vulkan. Dependencias por consumidor, presupuestos y carga continua pendientes. |
| LV 0.8 y 0.9 | Pendiente | Residencia, streaming SSD, TP precargado, retiro por valla y orquestacion completa. |
| LV 1.0-RC / 1.0 | Pendiente | Todas las puertas pertinentes y acuerdo de promocion. No tocar master por piloto. |

## Puertas CINE
| Puerta | Estado global | Falta |
|---|---|---|
| C01 Luz fisica | Amarillo | Comparar escenas/materiales con Cycles, balance de energia y visibilidad. |
| C02 Detalle | Amarillo | Varias pruebas locales aprobadas; ampliar a todas las rutas y resoluciones. |
| C03 Temporal | Amarillo | Reloj fijo resuelve el banco dinamico A/A, B/B y A/B a 720p (72/72 100%); faltan 1080p dinamico, TP, lluvia, fractura e invalidacion en escenas jugables. |
| C04 Caminos reales | Pendiente | Path tracing real con BVH y visibilidad fuera de pantalla; ruta hibrida no equivale a PT. |
| C05 Transmision/volumen | Amarillo | Vidrio/agua/humo existentes; validar IOR/extincion/occlusion y referencia. |
| C06-S cadencia | Pendiente | 60 sostenidos, p95/p99 y recorrido heterogeneo de 10 min. |
| C06-U uncapped | Amarillo | Pilotos IMMEDIATE; 3x3600, A/A, cuatro bancos, perfil y telemetria completos. |
| C07 / C07-L EXTREME LOAD | Pendiente | TTI, SSD, residencia, presupuesto RAM/VRAM, TP sin pantalla visible. |
| C08 robustez | Amarillo | Cuatro bancos reales, cambios de ventana, audio, input, carga y escenas mixtas. |
| C09 portabilidad | Amarillo | RTX 3060 fisica probada; hardware AMD y gama baja no probados. |
| C10 promocion | Pendiente | No promover hasta aprobar puertas pertinentes. |

## Objetivos de requisitos para Steam (NO anunciados)
- Minimo experimental: GT 1030 de 2 GB, 720p/30 FPS, raster sin RT, texturas y distancia escalables, presupuesto provisional de VRAM del juego 1.2-1.5 GB sujeto al presupuesto real del controlador/SO. Medir variantes de GPU/VRAM reales; CPU/RAM/SSD minimos por determinar. No afirmar compatibilidad antes de comprobar equipo fisico, extensiones Vulkan necesarias, carga de juego completa, percentiles, estabilidad y calidad.
- Recomendado objetivo: Ryzen 5 5600X, RTX 3060 12 GB, 1080p/60 FPS estandar, sin degradacion silenciosa. RAM/SSD por medir en build empaquetada. Hardware de referencia, no prueba de 60 sostenidos en todo el juego.
- Ultra: entusiastas, RT/PT adaptativo opcional cuando exista ruta real validada; resolucion, GPU y VRAM por medir. No es default.
- Declarar requisito comercial solo con build final probada fisicamente y margen de recursos; no extrapolar de un microbanco ni de VRAM trazada. No confundir motor maduro con juego terminado.

Referencias: EXAMEN-CINE-PLUSD.md, PLAN-LV-GPU.md, BETA.md,
VRAM-INVENTORY-01.md, LV-HISTORY-ALIAS-01.md, LV-HISTORY-SHARED-02.md.
