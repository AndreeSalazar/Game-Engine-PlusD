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
No se lanzo por detectar juego/prueba activo; falta ejecutar y comparar.
No se modifico VOID WORLD ni MASTER mientras ASTRA edita.
