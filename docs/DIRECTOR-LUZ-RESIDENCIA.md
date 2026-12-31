# Director de luz: residencia sin saltos al girar (31 dic)

En el Patio oficial hay 8 fuentes de luz adaptativas y el renderer tiene 8 slots.
El selector anterior podia desechar luces segun cinco muestras de camara,
aunque hubiera slots libres. En una reproduccion sintetica con la misma
distribucion general, el test de residencia inicial fallo: [7] en vez de
[0,1,2,3,4,5,6,7]. El culling de fuentes y la iluminacion por superficie
son responsabilidades distintas.

Nueva regla: si el pool completo cabe, conservar los IDs y el orden en todos
los angulos y desplazamientos, incluso fuera de pantalla. No rehacer/uploadar
slots por girar: es el shader de cada superficie el que evalua la influencia,
distancia, radio y oclusion. Conserva el tope de 8. Con mas fuentes sigue la
ruta adaptativa; para superficie directa, el cluster optativo 0.2 sigue
disponible. Cuando se activa el director por vision, usa focal de la camara del
cuadro actual, no el anterior. La proyeccion depende de focal y aspecto real.

Pruebas: escenario sintetico, banco 8 distribuido en dos hileras, 3 posiciones
(incluyendo fuera de radio), 360 angulos por posicion, ambos tipos de pool y
ambos selectores. 4.320 comprobaciones de actualizacion sin desalojo; 9 tests
del carril aprobados y gate ash completo (371 pruebas, 1 ignorada). Release
compila. Se conservo el examen del selector bajo competencia (>8).

Banco GPU preparado en tools/validation/light_turn_residency_qa.py: seis
capturas cortas a 640x360, -45/0/+45, banco fijo vs adaptive, validacion Vulkan.
La primera ejecucion se difirio por juego activo. En la rama de integracion
con ASTRA 5146391, se verificaron 12 capturas (144 cuadros, pase directo y
composicion final): los 691.200 pixeles del pase directo son identicos
entre banco fijo y adaptativo en los tres angulos. Final 691.199/691.200
exactos, diferencia maxima 1 RGB8. Primer par prediagnostico: max 2 RGB8.
Sin VUID ni errores de sincronizacion. La primera comparacion exigia
identidad final: se conserva ese resultado y se aisla el pase directo.
Evidencia: No incluye/LVC/LightTurn-Direct-20261231-1453/result.json.
Por separado, 36 cuadros CINE con 12 luces agrupadas, sombra span4096, vidrio
y humo posterior todos activos; Vulkan sync limpio. Evidencia local
CombinedLightsGlass-20261231-1453/run.log. No es prueba de rendimiento.
VOID WORLD intacto.
