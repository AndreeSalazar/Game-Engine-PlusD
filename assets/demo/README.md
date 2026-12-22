# Assets de prueba de PlusD

- `pup.glb` contiene el cachorro original de PlusD con una jerarquía articulada y los clips `Idle`, `Celebrate` y `Sleep`. Se regenera con `node tools/content/make-demo-pup.mjs`.
- `log.glb` contiene un tronco estático original de PlusD con UV y un PNG embebido de 128 × 128 generado por código. Se regenera con `node tools/content/make-demo-log.mjs`.
- `bed.glb` contiene una cama estática original de PlusD con marco, colchón y almohada. Se regenera con `node tools/content/make-demo-bed.mjs`.
- `eat.wav` contiene un efecto de comida sintético de PlusD. Se regenera con `node tools/content/make-demo-eat.mjs`.
- `step.wav` contiene una pisada sintética de PlusD. Se regenera con `node tools/content/make-demo-step.mjs`.

Los recursos de prueba están versionados. El ejecutable los incorpora para arrancar desde cualquier carpeta. Node.js se usa al regenerarlos.
