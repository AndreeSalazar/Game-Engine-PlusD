# Interacciones y materiales en PlusD

El nombre general es **física**. Empuje, contacto y fractura son
operaciones distintas; no todo objeto que se mueve ha sufrido daño.

| Categoría | Dueño | Qué hace hoy |
| --- | --- | --- |
| Empuje e impulso | `plusd-physics/impulse.rs` | Convierte un impulso en cambio de velocidad según la masa. No rompe enlaces. |
| Colisión y soporte | `plusd-physics/collision.rs` | Cajas, barrido contra sólidos y consulta de suelo. Las caras visibles no gobiernan la colisión. |
| Rotura y desprendimiento | `plusd-destruction` | Decide qué enlaces y apoyos ceden. Activa las piezas liberadas en el solver de cajas del laboratorio. |
| Material y unión | `plusd-destruction/materials.rs` | Densidad efectiva y cohesión de la pieza; junta de mortero, asiento de piedra o fijación por separado. |
| Efectos de rotura | Vulkan | Un evento opcional activa polvo de ladrillo, polvo gris de piedra o fibras de madera. No hay un collider por partícula. El acero no emite polvo por defecto. |

Una pieza o pared no se define sólo por su textura. **Ladrillo + mortero**
es un conjunto; **piedra + asiento** usa otro tipo de junta; **madera +
fijaciones** usa otra combinación. En este prototipo se eligen por par de
materiales; exportar un perfil de unión por objeto o que un ladrillo se
parta por dentro son pasos posteriores. La densidad de utilería hueca
es efectiva, no un dato de ingeniería. No hay física angular ni acero
dúctil todavía.

El polvo suspendido no es humo de combustión. El humo necesitaría otro
evento, otra duración y su propia fuente. Se puede cambiar el estilo
sin modificar el peso, los enlaces o la colisión.

Los [perfiles de fractura detallada](FRACTURA-DETALLADA.md) se editan en
`ProjectSettings/FractureMaterials.json`: separan umbral, uniones, cortes
y color de interior.

## Probar en Nieves

```powershell
.\tools\launchers\nieves\NievesVulkanFractura.cmd
pwsh -NoProfile -File .\tools\validation\nieves-physics\nieves-materials.ps1
```

- **P** empuja un objeto suelto o una pieza ya desprendida. Acércate a las
  cajas a la derecha del taller y apunta hacia ellas a menos de 2,8 m.
  Si lo primero que mira el jugador es un muro unido, no empuja a través
  del muro ni lo rompe por accidente.
- **R** conserva la prueba de rotura. La GPU dibuja una bocanada breve
  desde la rotura; el ladrillo es cálido, la piedra gris y la madera
  suelta fibras. Sin rotura no se genera polvo por ese evento.
- **B** reconstruye el taller si no ocupas su volumen. **F8** mantiene
  la linterna y la [Regla de Ojos](REGLA-DE-OJOS.md) no se altera.

La prueba compara el mismo cuadro de impacto con partículas habilitadas y
deshabilitadas. También ejecuta el recorrido físico: primero desplaza una
caja sin alterar uniones, luego verifica pared intacta, rotura y paso por
la abertura. Se guarda en `target/nieves-materiales/`.

**Verificación en la RTX 3060:** la caja de madera se movió **1,19 m**
sin romper ninguna unión; luego la fractura emitió `BrickDust` y el
personaje cruzó. La prueba comparó dos capturas a 1600×900 de la misma
fractura con el efecto activo y desactivado. La evidencia local queda en
`No incluye/Evidencia/Nieves-ash/2026-12-18/empuje-materiales/`.
