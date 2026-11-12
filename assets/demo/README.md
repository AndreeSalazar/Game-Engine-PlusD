# Assets de prueba de PlusD

- `pup.glb` contiene el cachorro original de PlusD con una jerarquía articulada y los clips `Idle` y `Celebrate`. Se regenera con `node tools/make-demo-pup.mjs`.
- `log.glb` contiene un tronco estático original de PlusD con UV y un PNG embebido de 128 × 128 generado por código. Se regenera con `node tools/make-demo-log.mjs`.

Los dos GLB están versionados. El ejecutable los incorpora para arrancar desde cualquier carpeta. Node.js se usa al regenerarlos.
