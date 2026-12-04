# Direct3D 12

`-Backend d3d12` abre el juego en Windows con el backend Direct3D 12 de
[`plusd-render`](../WGPU/plusd-render/). El selector `dx12` sigue siendo válido.

[`host_port_dx12.rs`](host_port_dx12.rs) es el ejemplo de diagnóstico de
HOST PORT. Cargo mantiene el nombre `host_port_dx12`, y la lógica gráfica
que utiliza vive junto al renderer compartido.

```powershell
cargo build --locked --offline --example host_port_dx12
```
