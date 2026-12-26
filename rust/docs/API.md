
# Rust API guide

The hosted guide is published on GitHub Pages. For a local preview, follow the repository’s [documentation build instructions](https://github.com/bokeh/contour/blob/main/CONTRIBUTING.md#documentation).

For the native tutorial, see the [Rust guide](https://contour.bokeh.org/rust/). The [TypeScript package](https://contour.bokeh.org/typescript/) manages WebAssembly buffers for JavaScript callers. The [Python package](https://contour.bokeh.org/python/) returns NumPy arrays. The [raw WebAssembly tutorial](https://contour.bokeh.org/webassembly/) explains direct ABI calls.

## Native quick start

The `bokeh-contour` package exposes the `contour` crate. The engine accepts two mesh layouts. In each case supply one scalar per vertex, then call `contours` again to replace the field. Run `cargo run --example grid` or `cargo run --example triangles` from the repository root to see the coordinates. The snippets below run under `cargo test`.

### Grid

Pass the width before the height. Scalars for row zero come first, with x varying fastest. The coordinate vectors can be separate axes, full row-major coordinate matrices, or one of each. When possible, pass separate axes to reduce input storage. Strictly increasing axes also allow faster setup on grids at least three columns wide.

```rust
use contour::{Engine, Layers};

fn main() -> contour::Result<()> {
    let mut grid = Engine::grid(3, 2, vec![0., 1., 2.], vec![0., 1.])?;
    let out = grid.contours(&[0., 1., 2., 0., 1., 2.], &[0.5, 1.5], Layers::Both)?;
    assert_eq!(out.paths, [0, 2, 4]);
    assert_eq!(&out.lines[0..2], &[[0.5, 1.], [0.5, 0.]]);
    assert_eq!(out.bands, [0, 1]);

    // The mesh is unchanged. Compute only the new line.
    let next = grid.contours(&[0., 0., 0., 1., 1., 1.], &[0.5], Layers::Lines)?;
    assert_eq!(next.lines, [[0., 0.5], [1., 0.5], [2., 0.5]]);
    Ok(())
}
```

### Triangles

Supply zero-based vertex indices in triples. A face mask has one byte per face, where nonzero excludes the face. The engine preserves the supplied connectivity. To represent a cutout, omit its interior triangles or mask those faces.

```rust
use contour::{Engine, Layers};

fn main() -> contour::Result<()> {
    let mut mesh = Engine::triangulation(
        vec![0., 1., 0., 1.], vec![0., 0., 1., 1.],
        vec![[0, 1, 3], [0, 3, 2]], Some(vec![1, 0]),
    )?;
    let out = mesh.contours(&[0., 1., 0., 1.], &[0.5], Layers::Lines)?;
    // This stroke stops on the shared diagonal because the first face is masked.
    assert_eq!(out.lines, [[0.5, 1.], [0.5, 0.5]]);
    Ok(())
}
```

### Sharing a mesh between workers

Call [`Engine::fork`] to give another worker its own output and scratch buffers on the same mesh. Both engines borrow the samples and levels only while `contours` runs, so they can read the same field at once. The caller chooses how to schedule the work. When splitting filled bands across workers, include the threshold at each split in both adjacent ranges so no band is lost.

## Layers and offsets

An ordinary isoline has higher values to its left. At exact-level contacts or plateaus, merged paths can contain segments in either direction. Samples equal to a threshold belong to the lower band. Band i covers `levels[i] < z <= levels[i + 1]`. At a saddle on a grid, the mean of the four corners selects which crossings connect.

Choose [`Layers::Lines`](https://contour.bokeh.org/api/contour/enum.Layers.html#variant.Lines), [`Layers::Fills`](https://contour.bokeh.org/api/contour/enum.Layers.html#variant.Fills) or [`Layers::Both`](https://contour.bokeh.org/api/contour/enum.Layers.html#variant.Both). Levels increase strictly. Infinite outer bounds work for open-ended intervals. A single level produces only isolines. With one level, requesting only fills is an error.

An offset is an element index into the next inner buffer. Consecutive offsets delimit a half-open range. Equal offsets represent an empty level or band. The first ring in a polygon is its counterclockwise exterior, followed by clockwise holes. Rings repeat their starting point. This example walks every polygon of the first band.

```rust
use contour::{Engine, Layers};

fn main() -> contour::Result<()> {
    let mut grid = Engine::grid(2, 2, vec![0., 1.], vec![0., 1.])?;
    let out = grid.contours(&[0., 1., 0., 1.], &[0.25, 0.75], Layers::Fills)?;
    for polygon in out.bands[0]..out.bands[1] {
        let p = polygon as usize;
        for ring in out.polygons[p]..out.polygons[p + 1] {
            let r = ring as usize;
            let points = &out.fills[out.rings[r] as usize..out.rings[r + 1] as usize];
            assert_eq!(points.first(), points.last());
            assert_eq!(points.len(), 5);
        }
    }
    Ok(())
}
```

For isolines the corresponding chain is `levels → paths → lines`. The output borrows the engine. To retain a path across updates, copy that slice before calling `contours` again. Clone the `Output` to keep all seven buffers.

## Validity and errors

Coordinates must be finite. Cells must have nonzero finite area, with neighbors on opposite sides of shared edges. The caller is responsible for an overlap-free planar mesh. A nonfinite scalar removes its incident triangles. With one missing grid corner, the other three form a triangle. A zero-area remnant is omitted. On a concave grid cell, the triangle can extend beyond the original cell and overlap a neighbor. The caller must ensure the active mesh stays planar and nonoverlapping. Use explicit triangles to control connectivity near such cutouts. Changing which samples are finite rebuilds the topology. For new coordinates, indices or face masks, construct another engine.

Constructors validate lengths. Mesh validation happens when extracting contours. Match [`Error`](https://contour.bokeh.org/api/contour/enum.Error.html) variants in Rust or use `?` to propagate them. [`Error::code`](https://contour.bokeh.org/api/contour/enum.Error.html#method.code) gives the corresponding WebAssembly code.

## Limits

By default, one extraction can produce 2,000,000 vertices across lines and fills, consider 4,000,000 intermediate edges and accept 65,536 thresholds. A closed ring counts its first point twice. Each cut counts once even when reused in two bands. A saddle counts twice, and an exact contact counts even if the segment collapses to a point. Domain boundary edges, whole or clipped, count once for each band they enter. These limits are inclusive. Zero permits none.

Use `Engine::set_limits` to change the limits for subsequent calls. If a call exceeds a limit, you can retry on the same mesh. This example allows a larger result while keeping the other defaults.

```rust
use contour::{Engine, Limits};

fn main() -> contour::Result<()> {
    let mut grid = Engine::grid(2, 2, vec![0., 1.], vec![0., 1.])?;
    grid.set_limits(Limits { max_vertices: 3_000_000, ..Limits::default() });
    Ok(())
}
```

In WebAssembly, call `instance.exports.set_limits(max_vertices, max_edges, max_levels)` before `levels`. Each instance has independent limits.

The limits bound geometry growth per call. The caller must still size the input mesh for available memory. The engine retains buffers between calls and uses 32-bit point IDs and offsets. High-degree vertices can make edge lookup quadratic. For bands with many holes, the engine indexes one point per hole by its y coordinate and skips holes once assigned. Shells that span the same range of heights can still require many checks for unassigned holes.

Coordinates and scalar values use 64-bit floating point. Very close crossings can round to the same point. If an apparent hole has no enclosing shell, the engine estimates the possible area error from rounding. It drops unresolved slivers and reports larger orphan holes as error `-6`. The estimate is approximate.

Cell and ring areas must be representable in 64-bit arithmetic. Extreme coordinate scales can overflow or underflow area calculations and return `Error::DegenerateCell`. Rescale such coordinates before extraction.
