# Nieves: nieve en las botas al entrar al refugio

```powershell
.\tools\launchers\nieves\NievesRefugioFab.cmd --forecast 17 --weather-at 86
```

Antes de entrar, da unos pasos en la nieve. Pulsa **F** mirando la puerta y
camina hacia dentro mirando el suelo. La nieve que traen las botas deja un
rastro breve: primero grumos, luego madera húmeda y al final piso seco.
Si inicias o te mueves dentro con las botas secas no se crean marcas.

## Implementación

- El contador de zancadas y la alternancia izquierda/derecha se comparten entre
  nieve, escalones y suelo. Cada suela guarda una reserva independiente;
  recoge material según la dureza y el hundimiento del contacto exterior.
  Los peldaños consumen parte de esa reserva y las tablas reciben el resto,
  cada vez menos en cada apoyo. El audio distingue la pisada de madera seca
  de la amortiguada por nieve o agua.
- Solo la cara superior de las tablas recibe las huellas. Se conserva la veta
  y se ajustan color y rugosidad al estar mojadas; los grumos visibles se derriten
  en unos segundos y la humedad desaparece como máximo a los 30 segundos.
  La madera de paredes y muebles no recibe el rastro.
- Se guardan hasta ocho huellas interiores. La prueba de límites del UBO
  sigue por debajo de 16 KiB. Se reutilizan la malla, el material y el pase
  de Vulkan; no hay texturas, decals geométricos ni colisiones nuevas.

## Prueba

```powershell
.\tools\validation\nieves-world\nieves-refuge-wet.ps1
```

Recorre el exterior, abre la hoja con la interacción normal y pasa por los
escalones con el controlador existente. Captura desde la misma posición con
botas secas, nieve fresca, al derretirse los grumos y al secarse. Exige los
controles de botas secas sin marcas y suelo recuperado idéntico.
