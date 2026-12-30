# COMPOSE-FAMILIES-01 — diagnóstico diferencial de composición

> **Alcance de esta bitácora:** evidencia histórica del laboratorio lab/gi-cine-01. El código se integra en master como experimental, no como promoción de calidad o rendimiento; consultar [estado y decisiones](LABORATORIO-CINE-2026-12-29.md). Los resultados y modos concretos pertenecen a sus revisiones originales.
Fecha: 2026-12-29. Autor del proyecto: Eddi André Salazar Matos.
Laboratorio GI-Adaptativo-01; master intacto.

## Contrato
PLUSD_COMPOSE_PROFILE exige UNCAPPED profile, GPU_TIMINGS, cuadros acotados,
entrada fija y sin captura/readback/trace. Cinco valores: ao, bounce, sun,
history_edges, bloom. Sin variable de entorno, todos los efectos conservados.
Se cambia una familia del shader para estimar su influencia en el tiempo
total de composición, no una medición aislada de instrucciones.
Sun omite la visibilidad solar y contacto del receptor principal, no las
consultas de luz de emisores secundarios dentro del rebote o reflejos.
History_edges omite resolución de borde e historial genérico, no todos
los reproyectores de reflexión. AO cambia también la entrada del rebote.
Los efectos son interdependientes: las diferencias NO se suman.
Las imágenes diagnósticas no son escenas equivalentes ni resultados C02.
No reportar su FPS como mejora del juego; solo orienta próximos cambios.
La variable se rechaza con measure/validate o modo ordinario.
Bit 8+ del campo de composición solo durante perfil, sin cambiar ABI.

## Datos de RTX 3060, 1920x1080, LV12, IMMEDIATE
361 cuadros por corrida, 120 warmup; media de los últimos 4 bloques GPU.
Dos controles A por escena; una corrida por cada familia (piloto).
| familia omitida | S17 ms | Encuentro ms |
| --- | ---: | ---: |
| control A1 | 4.889650 | 7.839025 |
| AO | 2.337500 | 6.073550 |
| rebote | 3.861625 | 5.325300 |
| sol/contacto receptor | 4.237675 | 7.546025 |
| historia/bordes | 4.786575 | 6.966700 |
| bloom | 4.094350 | 6.672975 |
| control A2 | 4.407350 | 7.522075 |
AO destaca en S17 (diferencia de 2.31 ms respecto a media A)
y rebote en Encuentro (2.36 ms). AO Encuentro ~1.61 ms.
La dispersión del control y diferencias de rutas impiden atribuir el
coste de forma aditiva o predecir el ahorro de una optimización.
Prioridad: oclu­sión primero, rebote después. La primera puede analizarse
en oclusion.glsl por banda/saturación exacta y muestreo; no bajar resolución
ni número de muestras sin examen visual. Considerar tabla constante de
direcciones y sqrt por índice, conservar operaciones y probar equivalencia
real debido a trigonometría/round de GPU. Separar cada candidato.

## Controles
- SPIR-V Vulkan 1.3 glslc/spirv-val correcto.
- Rechazo real de profile=ao con UNCAPPED measure antes de ventana.
- Perfil desactivado, S17 1080p 100% exacto; Multi 1080p
  99.977527% exacto, max 1/255, 0 pixeles >2; 24 cuadros, validación sin VUID.
- 55 backend + 162 bin = 217 pruebas, cero fallos, 1 microbench ignorado.
- Clippy lib/probe y bin sin avisos; backend sin preview check OK.
- Se corrigió guardia cfg del atributo compose_pcf_rect previo.
- Evidencia privada No incluye/GI-Adaptativo-01/COMPOSE-FAMILIES-01.

## Decisión L10
Instrumentación de laboratorio para observar, no optimización de producción.
No promover ni declarar CINE completo. Próxima intervención con C02 y
C06 por separado sobre AO, justificada con evidencia y sin degradar imagen.
