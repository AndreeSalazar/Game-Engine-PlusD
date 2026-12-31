# M36 · Gestos y ondas de resonancia

El encuentro selecciona la interpretación al comenzar la carga. El lector de movimiento y la presentación Vulkan comparten una pista de cuatro gestos con máscara de articulaciones. La escena del proyecto aporta la animación. No requiere activar la rama experimental del director.

## Contrato de movimiento

La cola opcional tras el reposo conserva el formato de PAC1. Con la palabra 0x50414332 (PAC2), el segundo u32 cuenta las poses totales de cuatro acciones consecutivas de igual duración. Se admiten de 8 a 4096 poses en múltiplos de cuatro. Siguen un peso por articulación en [0,1] y las matrices de piel 3 × 4 por pose y articulación. El backend comprueba longitud, pesos y valores finitos. El shader calcula la envolvente y las dos muestras dentro de la acción elegida. Un archivo anterior mantiene su único gesto y su cámara.

El anfitrión reconoce la etiqueta en la posición que sigue a los pesos, marcha y reposo. El perfil de presentación debe habilitar la acción. La fase normalizada lleva el índice del gesto en cuartos de intervalo. La última muestra se mantiene dentro del mismo intervalo y llega al peso cero. El encuentro conserva sus 15 pasos por segundo. La cámara interpola su recorrido con el acumulador y mantiene el control de orientación, las consultas de colisión y el modo de ojo fijo.

| Orden en el banco | Señal de entrada | Movimiento |
| --- | --- | --- |
| 0 | Blanco estrecho | Invocación dirigida |
| 1 | Grupo separado o descentrado | Barrido |
| 2 | Proximidad menor de 4 m o cuatro blancos | Contención |
| 3 | Talla desde 1,4 o reserva completa | Elevación |

La prioridad desciende de 3 a 0. Para evitar la repetición inmediata se alternan los gestos bajos y se cambia de hombro en elevación. La decisión visual se mantiene hasta terminar. En el paso 19 se vuelve a comprobar el cono y la cobertura para calcular daño y registrar hasta ocho contactos. El primer cuadro posterior usa la pose del paso 20. Los anillos permanecen en los contactos y el extremo emisor de los filamentos sigue las mandíbulas. Las ondas son cosméticas. Con más de cuatro contactos los anillos pasan de 22 a 12 lados. Las pruebas limitan la geometría adicional a 4096 vértices y 12288 índices. No incluye la geometría existente del arma ni el sistema de gotas.

## Verificación local

Ejecutar tools/plusd.ps1 -Offline -Run -Release -Backend ash -Project <proyecto> con PLUSD_VK_ENCUENTRO=pulse-study, PLUSD_PULSE_PRACTICE=1, PLUSD_VK_ENTRADA_FIJA=1, PLUSD_VK_VALIDATION=1 y PLUSD_VK_FRAMES=288. El ensayo integrado requiere un proyecto con encuentro, banco PAC2 y perfil de presentación. Las pruebas sintéticas de límites, cobertura, selección, repetición y recuperación no requieren el banco privado.

Windows, RTX 3060, Vulkan nativo, 192 pruebas de aplicación y 83 del backend superadas, una ignorada. Cuatro configuraciones a 1280 × 720 de 556 cuadros cada una. El ejecutable instalado completó también 600 cuadros sin captura a 1920 × 1080, raster, reflejo planar y superficie alta en 5,413 s (110,84 FPS medios). La muestra corta de un patio no mide los mínimos de una campaña ni el rendimiento con trazado de rayos.
