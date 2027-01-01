# M80 · Agarre y ondas de presión en Vulkan

El consumidor es el encuentro de costa en `plusd-vulkan`. Cuando el render muestra varios cuadros por paso de combate, la mano de apoyo y el objeto necesitan avanzar juntos. Las nuevas siluetas y un segundo frente retardado permiten distinguir el sentido del golpe mientras el actor se recupera.

## Contrato de la escena

El perfil v1 de `outbreak.resonance.companion_file` admite dos campos booleanos independientes. Ambos valen `false` si se omiten. Al migrar una escena, actualiza primero el ejecutable porque el lector anterior rechaza campos desconocidos.

| Campo | Efecto en la presentación |
|---|---|
| `continuous_grip` | Muestrea la pose del actor, la trayectoria, el agarre y el objeto con la fracción de paso acumulada. Si el último disparo inicia una recarga, la reacción al disparo tiene prioridad y el reajuste de la mano ocupa el intervalo restante. |
| `pressure_waves` | Añade el frente de aire del disparo, el acento de cierre y los frentes de las cuatro descargas. La geometría pequeña sigue la boca. El frente grande permanece en el lugar del impacto. |

La simulación de combate sigue a 15 Hz. El muestreo visual usa la fracción entre 0 y 1. Las consultas físicas conservan el instante entero. Cambiar la cadencia de presentación mantiene el alcance, los contactos y el consumo de munición.

Los cuatro primeros espacios de acción corresponden al cono frontal, el barrido oblicuo, los dos lóbulos de proximidad y la caída sobre el contacto más alto. Siguen disparo, entrega, recarga y recepción. El perfil, las trayectorias y las ocho acciones deben corresponder a la misma revisión del contenido.

## Coste y comprobación

El código vive en `src/vulkan/coast/outbreak/resonance`. El coste adicional es muestreo y geometría transitoria en CPU dentro del lote existente. Los ensayos de `companion/tests.rs` recorren 49 pasos, tres fracciones, cuatro gestos y ocho contactos por gesto. Comprueban datos finitos, índices válidos, frentes distintos y un máximo de 4096 vértices y 12288 índices por onda. El ensayo del disparo y la recarga exige menos de 1024 vértices de efectos del objeto. Estos límites corresponden a esas pruebas y excluyen las mallas de la escena.

Desde la raíz de PlusD, asigna a `$proyecto` la ruta de un proyecto local configurado con el perfil y las ocho acciones. En una consola de PowerShell de prueba ejecuta

```powershell
.\tools\plusd.ps1 -Offline -StructureOnly
$env:PLUSD_PULSE_PRACTICE = '1'
$env:PLUSD_VK_VALIDATION = '1'
$env:PLUSD_VK_ENTRADA_FIJA = '1'
$env:PLUSD_VK_ENCUENTRO = 'companion-study'
$env:PLUSD_ANIMATION_CONTACT_AUDIT = '1'
$env:PLUSD_VK_FRAMES = '858'
.\tools\plusd.ps1 -Offline -Run -Release -Backend ash -Project $proyecto
```

Revisa el apoyo en el retroceso, el cierre al recargar, la mano libre durante la separación y el contacto al recuperar. Comprueba también el registro de contactos rechazados. Para contrastar las siluetas, usa copias del encuentro con un objetivo aislado, dos separados, un grupo cercano y un objetivo alto. Las capturas, recursos y perfiles de ensayo se conservan fuera del motor.
