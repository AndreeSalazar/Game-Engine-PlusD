# LVC V6.4 - iluminación de mundo y cambios externos a cámara
31/12/2026. Autor Eddi Andreé Salazar Matos.

## Reglas de madurez
- Linterna Vectorial gobierna detalle visible, no existencia de efectos.
  Una malla fuera de la cámara puede proyectar una sombra visible.
  Su sustitución, retirada o cambio de luz debe invalidar el productor
  de sombras antes de que el receptor se dibuje.
- PLUSD_PROBE_WORLD_GRID=1: broadphase estático mundial XZ 5x5 para
  sondas de irradiancia. Construir en CPU al instalar el paquete de
  sondas. Cada celda conserva los IDs de todas las esferas que puedan
  afectarla, con margen conservador 0,25 m y envolvente local de 4096 m.
  La componente Y se comprueba en el test exacto de cada sonda, no
  se usa para excluir candidatos.
- Codificar 25 máscaras de 16 bits y cuatro palabras de cabecera en
  los carriles w reservados de los AABB del uniforme existente; las
  coordenadas xyz de oclusores no cambian. Los valores son enteros
  exactos en f32. No ampliar el límite de uniforme de 16 KiB, añadir
  buffers ni incrementar VRAM. Si hay datos incompatibles, rejilla
  densa, menos de cuatro sondas, coordenada inválida o fuera de la
  envolvente, volver al recorrido nativo de sondas.
- Mantener orden ascendente de fuentes, distancia, test exacto de
  visibilidad, respuesta del receptor, normal, reflectancia y luz
  actual. No cachear color ni radiancia vieja por píxel. El índice
  depende del conjunto de sondas, no de cámara, luz ni reloj.
  Un cambio de posición/radio de sonda exige reconstruir el paquete
  de escena con las dependencias. Altura grande y tipos dinámicos
  no se admiten por suposición.
- La calidad visual y la regularidad de tiempos son puertas separadas
  del aumento de FPS. Este candidato conserva ruta nativa sin marcador
  válido y permanece optativo: no demuestra beneficio de tiempo total.

## Gate de sombra fuera de cámara (V6.3)
tools/validation/lvc_world_maturity.py ROOT EXE SOURCE_SCENE OUTPUT.
Receptor plano, caster de prueba completamente fuera del frustum
(x=26..32, z=-12..-15), cambia posición, desaparece y vuelve con sol
distinto. Cámara fija. Vulkan RTX 3060, cuatro eventos, 320 cuadros
por control fresco y candidato. En cada evento máscara [0,0,0].
948 hits seguros entre eventos. Cuatro capturas de visibilidad
100% idénticas vs render fresco. El fresco cambia 10.251, 3.686 y
8.450 píxeles entre los eventos; la sombra se mueve y desaparece,
no es una igualdad trivial de un fondo sin sombra.

## Gate mundial de irradiancia
16 sondas originales dispersas y cuatro proxies de oclusión.
Retenidas 36 de 400 relaciones en 25 celdas: 91% menos candidatos
en la tabla, no 91% menos cómputo GPU. Capturas de cámara en posición
inicial, giro 180 grados, vuelta a la misma posición y cambio de
sol/luz puntual exterior. Fijar reloj del renderer SOLO en QA.
Cinco ejecuciones de 320 cuadros: vista de sondas A/B; normal A/B/A.
12 comparaciones de captura 100% exactas. 62.086 píxeles no negros
en la vista de sonda, retorno sin cambio bit a bit idéntico; cambio
de luz afecta 62.086 píxeles y máximo 87 códigos RGB8 como corresponde.
Primera ejecución con reloj mural, retorno normal max11, no certificada;
repetición determinista cierra la discrepancia. No ocultar el ensayo.

Banco final 2.240 cuadros en total; cero errores Vulkan detectados.
Media de cinco bloques Scene GPU normal: A 1,75188 ms, B 1,76218 ms,
A repetido 1,74514 ms. No mejora estable demostrada. Mantener
opción apagada por defecto. El índice es fundamento de dependencias
persistentes, no caché radiancia terminado. Siguiente criterio:
1) medir p95/p99 y cuadros fuera del presupuesto bajo escenarios
   representativos con actores, iluminación y VFX dinámicos A/B/B/A;
2) diseñar caché de transporte mundial con generaciones de cambios
   de material, geometría, oclusor y luz, asignar regiones afectadas;
3) validar streaming de regiones, cambios de escena y otras GPU;
4) no promover por reducción de candidatos ni ensayos sintéticos.

364 pruebas pasadas entre LVC, Loader, app y backend; una ignorada.
Clippy -D warnings aprobado. Evidencia local No incluye/LVC/WorldV64Final.
