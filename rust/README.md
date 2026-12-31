# Bokeh Contour for Rust

Extract isolines and filled bands from grids or triangular meshes. The
`bokeh-contour` package exposes the `contour` crate.
The Rust kernel has no dependencies and uses only safe Rust.

| Thermal plate · Marching triangles | Wave interference · Marching squares |
| --- | --- |
| [![Temperature bands around a bore in a triangular mesh](https://contour.bokeh.org/screenshots/thermal-plate.webp)](https://contour.bokeh.org/webassembly-demo/?scene=plate) | [![Contour bands from two wave sources on a grid](https://contour.bokeh.org/screenshots/wave-interference.webp)](https://contour.bokeh.org/webassembly-demo/?scene=waves) |

```sh
cargo add bokeh-contour
```

```rust
use contour::{Engine, Layers};

fn main() -> contour::Result<()> {
    let mut grid = Engine::grid(2, 2, vec![0., 1.], vec![0., 1.])?;
    let contours = grid.contours(&[0., 1., 0., 1.], &[0.5], Layers::Lines)?;
    assert_eq!(contours.lines, [[0.5, 1.], [0.5, 0.]]);
    Ok(())
}
```

See the [Rust guide](https://contour.bokeh.org/rust/) and
[API reference](https://contour.bokeh.org/api/contour/) for mesh
construction, masking, worker sharing and the output arrays.
