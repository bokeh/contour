# Contour Lab

Run the interactive application from the repository root with Rustup and Cargo.

```sh
cargo run --locked --release -p contour-demo
```

Choose a scene in the window or pass its flag after `--`. For example, `cargo run --release -p contour-demo -- --stress` opens Plate stress. Select a screenshot to see the full-size image.

## Marching squares

| Wave interference `--waves` | Vortex street `--wake` |
| --- | --- |
| [<img src="screenshots/wave-interference.webp" alt="Blue and orange wave fronts from two sources with a bold zero contour" width="440">](screenshots/wave-interference.webp) | [<img src="screenshots/vortex-street.webp" alt="Alternating red and blue vortices downstream of a cylinder" width="440">](screenshots/vortex-street.webp) |
| Play the waves or scrub their phase. The bold lines mark zero displacement. | Drag to stir the wake. Pause to inspect a vortex, then press Play to continue. |

| Maine islands `--tides` | Julia set `--julia` |
| --- | --- |
| [<img src="screenshots/maine-islands.webp" alt="Green islands off Stonington with blue depth contours in the channels" width="440">](screenshots/maine-islands.webp) | [<img src="screenshots/julia-set.webp" alt="A Julia set with nested coral and teal bands around dark spirals" width="440">](screenshots/julia-set.webp) |
| Raise the water around Stonington. Toggle **Depth contours** to reveal submerged channels. | Zoom at the pointer to reveal finer spirals. Drag to pan. |

**Cylinder flow** (`--cylinder`) shows streamlines on a polar grid. Drag to turn the incoming flow. Toggle **Show grid** to see how the cells get smaller near the cylinder.

[![Streamlines bending around a cylinder on a grid of concentric rings and radial spokes](screenshots/cylinder-flow.webp)](screenshots/cylinder-flow.webp)

## Marching triangles

| Thermal plate `--plate` | Plate stress `--stress` |
| --- | --- |
| [<img src="screenshots/thermal-plate.webp" alt="Temperature bands on a triangular mesh refined around a heat source and circular bore" width="440">](screenshots/thermal-plate.webp) | [<img src="screenshots/plate-stress.webp" alt="Stress contours around a circular hole under tension and compression" width="440">](screenshots/plate-stress.webp) |
| Drag the heat source and watch the fine triangles follow it. The mesh stays fine at the bore. | Drag to rotate the loads. Adjust the cross load and watch the peak stress at the bore. |

| Electrodes `--electrodes` | Membrane `--membrane` |
| --- | --- |
| [<img src="screenshots/electrodes.webp" alt="Voltage around three strip electrodes" width="440">](screenshots/electrodes.webp) | [<img src="screenshots/membrane.webp" alt="Deflection around three pressure patches and a fixed collar" width="440">](screenshots/membrane.webp) |
| Vary the voltage at A, B and C. Watch the spacing between equipotentials. | Reverse a pressure to lift one part of the membrane and depress another. |

**River canyon** (`--river`) compares simulated runoff erosion with flooding along the San Juan River in Utah.

[![Blue flood contours winding through the red cliffs of the San Juan River](screenshots/river-canyon.webp)](screenshots/river-canyon.webp)

## Controls

Each demo reports the grid dimensions or triangle count. Release the density slider to resample the field. **Lines** toggles isolines, **Show mesh** reveals the triangles and **Reset** restores the current example.

**Graded mesh** concentrates triangles around the bore, heat source, contact edges, pressure patches or steep canyon walls. Turn it off for more uniform spacing at roughly the same triangle count. The canyon uses the original relief so water and erosion can change without remeshing.

The thermal plate refines the mesh as you drag at densities up to 125. On denser plates, you can preview the temperature on the existing mesh and release to refine around the new position. The triangle count depends on how the two fine regions overlap. At density 860 the plate has about a million triangles.

The maps use [embedded elevation data](data/README.md). Select **Absolute** for fixed land elevations or **Relative** for height above the selected **Water level**. **Depth contours** show the depth below that surface. Maine includes seabed data. In Utah the blue bands show hypothetical flooding above the mapped terrain. **Erosion** lowers the terrain in a simplified runoff model. **Hillshade** lights the resulting surface.

The Julia set recomputes escape times and contours when you zoom or pan. Each doubling above 1× adds 12 iterations to the initial 192. The colour scale follows the visible escape times. **Reset** restores the full view.

The vortex street plays continuously. A drag adds a local swirl that follows the pointer. Release it to drift downstream and fade in six seconds. This is an illustrative field.

[Cylinder flow](src/scenes/cylinder.rs) samples the stream function for [ideal flow around a cylinder](https://farside.ph.utexas.edu/teaching/336L/Fluidhtml/node74.html). The arrow shows the direction of the incoming flow. **Circulation** sets Γ/(2πUR), where U is the incoming speed and R is the cylinder radius. Positive values add counterclockwise flow. The rows of the grid are spaced logarithmically in radius. The last column repeats the first to complete the circle.

**Plate stress** uses the [Kirsch solution](https://docs.itascacg.com/itasca920/3dec/docproject/source/examples/CylindricalHoleInAnIEM.html) for a circular hole in an infinite elastic plate. The primary tension is 100 MPa. Adjust the perpendicular load from −100 MPa (compression) to +100 MPa (tension). The colours show [von Mises stress](https://mechanics.ju.se/SolidMechanics/YieldCriteria.html) divided by its far-field value. The bore shows the analytical peak in MPa. Set the cross load to zero for a 300 MPa peak, or to +100 MPa for a uniform 200 MPa around the rim.

## Finite-element examples

Both scenes use [linear triangular elements](src/scenes/fem.rs) on the displayed mesh. Each mesh change solves three unit load cases. Moving a slider combines their nodal values and recomputes the contours. Mesh density runs from 20 to 110 in these scenes to keep the solve interactive.

* [Electrodes](src/scenes/electrodes.rs) solves Laplace’s equation on a uniform resistive sheet. The outer edge is grounded. Vertices inside each rounded contact are held at its selected voltage. A neutral colour band from −0.1 to +0.1 V includes the grounded frame.
* [Membrane](src/scenes/membrane.rs) solves for the small deflection of a 100 × 70 mm sheet under 14 N/m tension. Its edge and the rim of the 16 mm hole are fixed. Each slider sets the peak pressure in a circular patch of radius 10 mm. Negative pressure pulls in the opposite direction.

## Browser demo

Build the API docs and a standalone demo from the repository root with Python 3.11 or newer.

```sh
python tools/dev.py docs
```

Open `target/interactive/doc/contour/wasm.html` or copy it anywhere. It embeds the release contour kernel, a separate demo mesher, both palettes and their license notices. The demo runs without a web server or JavaScript packages. The [raw WebAssembly example](../wasm/examples/wasm.mjs) shows how to load the kernel, update a field and read its geometry. The corresponding tutorial is available at [WebAssembly tutorial](https://contour.bokeh.org/webassembly/).

* **Thermal plate** uses marching triangles. Drag the source or focus the plot and use the arrow keys. Change the heat input or show the mesh. The browser rebuilds the graded mesh once per animation frame as the source moves. Fine triangles follow the source while the bore stays fixed. Heat input and display controls reuse the current mesh.
* **Wave interference** uses marching squares. Press **Play** or adjust the phase. The heavy line marks zero displacement.

The [Rust example](examples/web.rs) prepares the source position, levels and palettes. The private [demo mesher](mesher/) shares the native [graded plate generator](src/graded.rs). It has its own WebAssembly memory and passes coordinates and faces to the contour kernel. This helper belongs to the demo and is separate from ABI v1. The [HTML template](wasm.html) samples the fields in JavaScript, calls the [WebAssembly interface](../wasm/ABI.md) for lines and bands and draws on Canvas. The mesh overlay uses a single `Path2D` built from SVG path data. The timing covers only `run()`, excluding remeshing and drawing.

## SVG examples

The [plate](examples/plate.rs) and [waves](examples/waves.rs) examples write SVGs to `outputs/` in the repository root. Use `--no-default-features` to skip the desktop backend.

```sh
cargo run --locked --release -p contour-demo --no-default-features --example plate
cargo run --locked --release -p contour-demo --no-default-features --example waves
```

## Code layout

The [launcher](src/main.rs) selects a scene and opens the window. [Scene modules](src/scenes/) own their field formulas, palettes and defaults. The electrode and membrane scenes share a small [finite-element solver](src/scenes/fem.rs) for their generated meshes. This solver belongs to the demos, not the contour library.

[Field](src/field.rs) constructs the mesh, caches the three finite-element responses, samples values and computes contour geometry without a window. [The GUI](src/gui/mod.rs) handles controls and pointer input. [Drawing](src/gui/drawing.rs) owns its texture caches, annotations and legends. The [SVG examples](examples/) and desktop app share the [Plotters renderer](src/plot.rs).

Scenes use one shared `Controls` value and explicit selection in the field and GUI modules. Adding a scene requires updating those selections along with its defaults and controls. Each numerical formula stays in its scene module.
