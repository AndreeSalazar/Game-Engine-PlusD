# Zona Cero · Muelle 07

Shooter original en tercera persona para escritorio. Limpia un muelle en cuarentena y llega al portón verde del norte. Hay 20 infectados repartidos en tres oleadas. El de mayor tamaño aparece en la última y resiste varios disparos. Conservar una ruta de retirada ayuda a evitar que te rodeen.

## Jugar

Abre [index.html](index.html) en Chrome o Edge con WebGL 2. Pulsa **Clic para jugar**. El navegador puede capturar el ratón. Esc lo libera. Si el navegador deniega la captura, arrastra con el ratón o usa las flechas.

En Windows, abre [Jugar PlusD.cmd](Jugar%20PlusD.cmd) desde este repositorio con PowerShell 7, Rust, dependencias de Cargo en caché y un controlador Vulkan compatible. El acceso llama al lanzador del motor y espera a que terminen sus pruebas. Para la primera preparación de una instalación sin caché usa el comando de abajo sin `-Offline`.

| Acción | Web | PlusD nativo |
| --- | --- | --- |
| Empezar | Clic o Intro | F o clic |
| Moverse y girar | WASD y ratón o flechas | WASD y flechas |
| Disparar | Clic izquierdo mantenido o E | F mantenida o clic individual |
| Apuntar | Clic derecho, daño extra en la cabeza | Asistencia horizontal al objetivo visible más cercano dentro del cono frontal |
| Recargar | R | R |
| Pausa | P o Esc | P |
| Reiniciar | Menú de pausa o fin | E |
| Correr y saltar barreras | Shift izquierdo y espacio | Rodea las barreras |
| Curar y ralentizar | F usa un botiquín. Q consume cuatro bajas para ralentizar la horda cuatro segundos | Solo web |
| Sonido | M | Sin efectos de audio |

La versión nativa muestra vida, cargador y oleada en el título de la ventana. El HUD sobre la imagen, la cartelería con texto, las partículas, los efectos de impacto y las habilidades adicionales pertenecen a la web. Ambas rutas son raster y tienen distintos materiales, luz y controles.

## Volver a generar el contenido

Desde la raíz del repositorio, con Node.js 24 para las herramientas de contenido. No se necesitan paquetes de npm ni un servidor para jugar.

```powershell
node "projects/Zona Cero/export.mjs"
node "projects/Zona Cero/export.mjs" --check
node --test "projects/Zona Cero/test.mjs"
node "projects/Zona Cero/portable.mjs"
.\tools\plusd.ps1 -Offline -Run -Backend ash -Sector "projects/Zona Cero/Assets/Muelle.scene.json"
```

El primer comando regenera los siete archivos de contenido en Assets y ProjectSettings. El segundo compara los bytes contra las fuentes. El cuarto crea un único HTML transportable en `target/Zona Cero.html`. El juego del repositorio conserva la versión modular para edición. El arranque ash usa `-Sector`. El manifiesto identifica la escena y no implica compatibilidad con el cargador de proyectos WGPU.

## Carril ZC01

| Contrato | Alcance |
| --- | --- |
| Qué hace y por qué | Evalúa cómo trasladar una misión creada para el navegador a la aplicación Vulkan de PlusD. |
| Entradas | Web/model.js y Web/port.js generan geometría original, materiales por vértice, esqueleto, poses, obstáculos y oleadas. Coordenadas en metros, Y arriba y frente −Z. Sin modelos ni música de terceros. |
| Entregas | WebGL 2 local, sector de Costa, tres mallas ASH1 indexadas, clip de marcha y reposo con siete huesos, ocho luces y manifiesto. |
| Dueños | Esta carpeta contiene el contenido y el cliente web. src/vulkan/coast/outbreak.rs simula la misión nativa y prepara la malla de la horda. coast/mod.rs y daylight.rs cargan los datos opcionales. src/bin/plusd-vulkan.rs conecta cámara, teclado, clic y título. |
| Prueba de salida | Regeneración idéntica, pruebas de combate web y Rust, controles del lanzador, disparo real en ambos clientes, comprobación visual y ciclo de ventana Vulkan. |

El modo nativo solo se activa con el bloque `outbreak` en un sector plano y caminable. Las oleadas son listas de triples X, Z y escala. El objetivo final es un par X, Z. Las mallas se mantienen dentro de la carpeta del sector. El exportador convierte los colores a lineal y descarta las propiedades exclusivas del shader web.

La simulación de la horda nativa funciona a 15 pasos por segundo. Los enemigos comparten rutas por las esquinas de obstáculos. La aplicación agrupa hasta ocho enemigos en una capa dinámica y la vuelve a subir al avanzar. Esto permite usar el renderer actual y tiene un coste de CPU y sincronización. No se ha medido un presupuesto para multitudes mayores. Las pruebas de lógica usan la misión completa y la comprobación de GPU cubre el arranque y los primeros disparos.
