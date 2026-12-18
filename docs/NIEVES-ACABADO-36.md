# Nieves: hoja de ruta de acabado visual

**Meta:** un recorrido de 60 segundos en Vulkan, desde un primer plano de una huella hasta una vista abierta del refugio. Inspiración: las charlas de Santa Monica sobre [desplazamiento de nieve](https://www.gdcvault.com/play/1028917) y [composición de paisajes e iluminación](https://sms.playstation.com/stories/gdc-2023-presentations/media/989). Los 36 puntos son objetivos de PlusD, no una lista del estudio ni una promesa de copiar su motor.

**Estado:** A1–A5 implementados en la [cubierta experimental](NIEVES-NIEVE-PROFUNDA.md), con comparativas desde dos ángulos. A6 y B9 tienen una primera prueba de presión por cadencia/giro y deduplicación con tope; todavía no hay arrastre, animación de pie ni compactación persistente. B7 tiene un primer espesor visual mayor fuera del camino y variación suave por viento. B10 verificó uniones entre niveles fino y grueso en la cubierta local, con detalle por distancia. B11 conserva hasta 256 huellas por sector, sin subir de 16 marcas en GPU; se verificó un regreso por el portal. Faltan cubrir más zonas, verificar transiciones de LOD en escenas más grandes y guardar huellas en disco. B12 ya tiene polvo de botas y contactos de escombros en la altura de la cubierta visual; también hay [tres respuestas de huella, polvo y sonido](NIEVES-SUPERFICIES.md) según dureza. El [relleno visual según abrigo](NIEVES-RELLENO.md) vuelve a dejar la superficie sin huella en el claro. Aún no hay colisión por partícula ni acumulación física. Los abetos, el faldón de nieve del techo y la luz de las ventanas tienen una primera [pasada exterior verificable](NIEVES-REFUGIO-ARTE.md). El resto sigue abierto. No dar por terminado un punto por tener una captura bonita: debe pasar su prueba, también en movimiento.

## A. Huella en primer plano

1. Suavizar el contorno cerca de cámara sin aumentar la densidad de toda la nieve.
2. Separar talón, arco y punta para reconocer una bota.
3. Hacer la transición de pared a fondo progresiva, no vertical.
4. Acumular más nieve hacia el lado al que empuja la bota; evitar el anillo uniforme.
5. Dibujar la suela bajo la nieve compacta y filtrarla al alejar la cámara.
6. Variar la huella al correr, girar, frenar o arrastrar el pie.

**Cierre:** la misma caminata desde arriba y desde el suelo. La silueta se entiende sin sombra, el fondo no parece un agujero y el detalle fino no tiembla durante el paneo.

## B. Nieve que responde al mundo

7. Definir espesor local: polvo en acumulaciones, costra en pendientes, poco espesor en camino.
8. Hacer que la animación coloque los pies sobre esa superficie y no sobre un plano fijo.
9. Compactar una pisada repetida sin seguir profundizando indefinidamente.
10. Conectar teselas de nieve sin grietas ni bordes rectos visibles.
11. Conservar marcas al alejarse y volver con un presupuesto de memoria.
12. Compartir el estado entre botas, escombros y deslizamientos; dejar que una nueva nevada cubra la marca.

**Cierre:** caminar en círculo, pisar una huella anterior, salir de la zona y regresar. Comprobar que cambie de forma y se recuerde donde corresponde, incluso al cruzar una costura.

## C. Materiales y objetos

13. Distintos acabados para nieve fresca, compactada, húmeda y hielo.
14. Reflejo de cristales a ángulo bajo, sin destellos en movimiento.
15. Separar corteza, acículas y nieve acumulada en los pinos.
16. Variar la nieve del techo según borde, viento, inclinación y encuentros.
17. Distinguir pintura o corteza, mortero y cara interior de fractura; conservarlo al girar.
18. Mejorar variación a tres escalas en madera, piedra y nieve; eliminar patrones obvios.

**Cierre:** detalle de material bajo luz cálida, fría y rasante, a dos distancias. Las propiedades siguen siendo reconocibles sin cambiar la exposición.

## D. Luz, aire y color

19. Luz cálida del refugio visible en el umbral y en la nieve inmediata.
20. Sombra nítida en contacto y más suave al separarse del objeto.
21. Rebote de cielo que conserve detalle dentro de huellas en sombra.
22. Niebla baja separando valle, bosque y crestas.
23. Exposición estable al salir y entrar al refugio, sin blanco recortado.
24. Perfiles Natural y Cine como comparativa, no como sustituto del trabajo de materiales.

**Cierre:** recorrido continuo exterior-interior-exterior. La ropa, madera y nieve conservan detalle y ninguno de los perfiles necesita exagerar el contraste global.

## E. Composición y ambiente

25. Diseñar llegada en planos: primer término, portal, refugio y horizonte.
26. Bosques asimétricos, huecos, pinos jóvenes, inclinados y maduros.
27. Siluetas de montaña con crestas, roca expuesta y corredores de nieve.
28. Detalles que expliquen el uso del sitio: leña, cuerda, marcas cerca de la puerta.
29. Viento coherente entre ramas, copos, nieve de impacto y bruma.
30. Sonido distinto para nieve seca, compactada y hielo.

**Cierre:** desde tres cámaras se distingue el lugar por su silueta y sonido, no solo por el color de la nieve.

## F. Calidad en movimiento y rendimiento

31. Conservar tres cámaras de control: huella, refugio y panorama.
32. Automatizar un minuto con marcha, giro, derrumbe, ida y regreso.
33. Revisar temporalmente ramas, sombras y brillos sin jitter visible ni estelas.
34. Suavizar transiciones por distancia sin saltos de malla ni desaparición de restos.
35. Medir CPU, GPU y memoria por separado en RTX 3060; 16,67 ms es el total de cuadro a 60 FPS.
36. Repetir comparativas con luz, clima, ruta, cámara y semilla fijados; probar también un escenario distinto al control.

**Orden:** A → B local → C y D en el refugio → E → F a escala. F empieza desde el primer cambio para detectar regresiones; no se deja para el final.
