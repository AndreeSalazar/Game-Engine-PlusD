# PlusD — ruta de iluminación y herencia de contenido, v0.1

Blender dirige el aspecto y prepara los datos; PlusD ejecuta una representación
compilada en tiempo real. La fuente permanece intacta y los activos del juego
privado no pertenecen al repositorio abierto del motor.

| Puerta | Criterio de cierre | Estado |
| --- | --- | --- |
| Materiales | Base color lineal, rugosidad, metalicidad, normales, emisión y transparencia por material; sin sustitución silenciosa ni ruido procedural ajeno | Parcial: PBR/atlas anterior en funcionamiento; importación general pendiente |
| Luces | POS/dir/tamaño y forma disco, elipse, rectángulo; comparación por cámara, después selección espacial de todas las luminarias y penumbra real | Candidato v0.8: 8 emisores tipados locales; visibilidad de área aún aproximada |
| Rebote | Reflectancia difusa explícita, reciprocidad emisor/receptor, oclusión, conservación de energía; probar parche rojo y superficies mates/metal | Parcial: rebote en pantalla de un salto; el canal ambiental sigue siendo proxy, no albedo |
| Sombras | Dirección y contacto correctos; actores y geometría dinámica; sin manchas, fugas ni dobles; conservar calidad en movimiento | Candidato espacial descartado; ruta anterior conservada |
| Reflejos | Fresnel RGB, rugosidad y normal, sin brillo en hemisferio oculto; separar película húmeda, metal y tejido | BRDF coherente validado; reflejos de objetos dinámicos fuera de pantalla pendientes |
| Color | Exposición, tone mapping/color management calibrados frente a Blender; no confundir AgX y curva actual de PlusD | Pendiente |
| Rendimiento | Comparar A/B/B/A, frames p50/p95/p99, VRAM y temperatura, 1080p/60 objetivo Estándar; sin cambio de calidad oculto | Parcial: Aurora 0.7 compacta +37,8%; aún lejos de 60 FPS |

## VULKAN — luces de área, primer corte

El fichero de luces local de la escena conserva los cuatro campos históricos
(position, radius, color, lumens). El autor puede ampliar una entrada con
area: { shape: "disk" | "ellipse" | "rectangle", direction: [x,y,z],
right: [x,y,z], size: [ancho,alto] }. No se pierde la ruta punto si area falta.
Dirección y eje derecho unitarios y ortogonales; tamaño positivo en metros,
disco circular, sin valores no finitos. No admite spot-shadow sobre un área:
ese contrato sería enganoso hasta implementar visibilidad de emisor finito.
El límite conserva ocho entradas por escena.

El shader aproxima la emisión finita con el punto representativo del disco,
elipse o rectángulo más cercano al receptor, caída con varianza espacial,
coseno unilateral de emisión y ensanchamiento del lóbulo especular según
tamaño angular. No es integración LTC ni path tracing: la corrección del área
y la visibilidad múltiple se reservan para una puerta futura.
No se pretende convertir vatios de Blender automáticamente a lúmenes exactos.
Composición/volumen/rayos de reflejo aún pueden usar el proxy puntual antiguo.
Los datos de área ocupan 256 bytes en un descriptor uniforme independiente,
binding 11, con offset 16384. El bloque estándar anterior conserva su contrato
y límite garantizado (16 KiB por descriptor). Carga actualizada con la valla
del fotograma, sin necesidad de nuevas APIs del driver.

## Evidencia de salida

- 205 pruebas ash aprobadas; Clippy y estructura. El test del paquete conserva
  slots sin forma y rechaza tamaños, ejes, NaN y conteo no válidos.
- Caso privado Aurora 0.8: 34 emisores de disco identificados en la fuente;
  8 lámparas de área seleccionadas por vista de las seis vistas.
  Fuente SHA-256 intacta; el script exportó posiciones, orientación y tamaño
  evaluados en frame 120. La escena activa del juego no se sobrescribe.
- Dos vistas, 24 frames a 720p, A (0.7 sin área) vs B (0.8 con área), mismo
  ejecutable y hardware. Capturas y logs privados en No incluye/Aurora-06/Area-01.
  Se observó mayor aporte del acceso y superficies. La comparación no
  certifica paridad con Blender, sombras de área, fps fluido ni GI completa.
- BRDF previo: commit 0f5e846, sombra direccional idéntica en A/B; Andén RT se
  ejecutó sin tocar checkpoint. Índices espaciales alternativos archivados,
  no promovidos porque no redujeron el tiempo de sombras.

## Criterio de promoción

Un ensayo no se promueve por compilar. Se conserva el anterior si la diferencia
visual no respeta la fuente, si falla la validación, o si el coste no satisface
el presupuesto medido. Funcional, fidelidad y rendimiento se registran de forma
independiente. Próximo corte: entregar reflectancia difusa y rugosidad/metalicidad
autorizadas desde los materiales Blender, sin reinterpretar los colores como
madera o piedra procedural.