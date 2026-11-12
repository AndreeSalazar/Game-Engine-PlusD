# Assets de prueba de PlusD

- `pup.glb` contiene el cachorro original de PlusD con una jerarquía articulada y los clips `Idle`, `Celebrate` y `Sleep`. Se regenera con `node tools/make-demo-pup.mjs`.
- `log.glb` contiene un tronco estático original de PlusD con UV y un PNG embebido de 128 × 128 generado por código. Se regenera con `node tools/make-demo-log.mjs`.
- `bed.glb` contiene una cama estática original de PlusD con marco, colchón y almohada. Se regenera con `node tools/make-demo-bed.mjs`.

Los GLB están versionados. El ejecutable los incorpora para arrancar desde cualquier carpeta. Node.js se usa al regenerarlos.
