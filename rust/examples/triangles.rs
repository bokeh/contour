//! Extract two isolines and the filled band between them on a small mesh.
use contour::{Engine, Layers};

fn main() -> contour::Result<()> {
    let x = vec![0., 2., 0., 3.];
    let y = vec![0., 0., 1., 2.];
    let triangles = vec![[0, 1, 3], [0, 3, 2]];
    let mut mesh = Engine::triangulation(x, y, triangles, None)?;

    // One sample per vertex. Both triangles share the edge from 0 to 3.
    let z = [0., 1., 0., 1.];
    let out = mesh.contours(&z, &[0.25, 0.75], Layers::Both)?;
    for path in out.paths.windows(2) {
        println!("Line  {:?}", &out.lines[path[0] as usize..path[1] as usize]);
    }
    for ring in out.rings.windows(2) {
        println!("Ring  {:?}", &out.fills[ring[0] as usize..ring[1] as usize]);
    }
    Ok(())
}
