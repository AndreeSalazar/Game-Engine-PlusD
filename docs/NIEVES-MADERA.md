# Nieves: madera aserrada del refugio

```powershell
.\tools\launchers\nieves\NievesVentisca.cmd --forecast 17
.\tools\launchers\nieves\NievesVentisca.cmd --forecast 17 --refuge-wood-classic
```

La fachada anterior repetía bandas verticales de una normal de atlas sobre
tablas horizontales. Debajo del farol parecían estrías regulares de plástico o
lámina. El modo pulido usa un material procedural para las tres variantes de
alerce del refugio. Los restantes objetos siguen en su material anterior.

- Las vetas siguen el largo de la tabla o del marco, se curvan cerca de algunos
  nudos y se filtran al alejarse. Los tonos, uniones y nudos no arrancan en el
  mismo sitio en cada tabla. La base cerca del plinto se oscurece más.
- El acabado mate suaviza el reflejo de la lámpara sobre el alerce sin quitar
  su luz difusa ni cambiar las bombillas o el vidrio. No hay texturas nuevas
  ni se modifica la malla. Solo cambia el significado de los espacios que ya
  existían para las coordenadas de material de esos vértices.

Referencias visuales: [Skylark Cabin de Barry Connor Design](https://www.barryconnordesign.co.nz/skylark-cabin)
para el alerce aserrado en una construcción alpina, y [Haus Gapfohl de Bernardo Bader](https://www.bernardobader.com/projekt/huette-gapfohl)
para el ritmo de las tablas. Como apoyo para el desgaste exterior, ver el
[capítulo sobre acabados del Forest Products Laboratory](https://research.fs.usda.gov/treesearch/62269).
No se incorporaron fotos de referencia como texturas.

```powershell
pwsh -NoProfile -File tools/validation/nieves-world/nieves-madera.ps1
```

La prueba congela el clima, la cámara y las ramas; compara el alerce de frente y
de lado, y verifica que el cielo no cambie y que el vidrio conserve su luz
cálida. El test del modelo verifica que el material y la geometría del vidrio
siguen intactos; en la captura puede cambiar un poco la luz que rebota cerca.
