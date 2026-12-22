# Nieves: luces locales en el refugio y el recorrido del relé

El porche, los puntos de luz de la escena y las balizas del relé ahora usan
una caída angular suave además de su caída por distancia. El porche conserva
su ámbar y las balizas conservan el verde azulado: se comparte el tratamiento
de la luz, no el color. Las balizas siguen dependiendo del estado del relé.
La configuración no cambia los otros proyectos del motor.

El farol del porche distingue carcasa opaca, difusor y cara inferior. El vidrio
de las ventanas conserva escarcha, un brillo central gradual y los reflejos
fríos de canto. La madera de la fachada recibe la iluminación de su fuente
local, sin que el rebote de pantalla vuelva a copiar la silueta brillante.
En el refugio, el reflejo cian del piso se desvanece gradualmente, aumenta su
difusión en las tablas secas y conserva algo de brillo sin dibujar un disco
con borde duro. Las huellas húmedas conservan su respuesta propia.

No hay ray tracing, texturas nuevas ni un pase de iluminación adicional.
Comparación en vivo: `--practical-flat` conserva el aspecto previo. Las
capturas reproducibles de fachada, piso desde dos ángulos y relé se generan
con `.\tools\validation\nieves-lighting\nieves-practicals.ps1`, con exposición fija y sin bloom.
Resultados en `target/nieves-practicals/`.
