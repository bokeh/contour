//! Small API recipes used by the guide.
use contour::{Engine, Layers};

fn main() -> contour::Result<()> {
    reuse()?;
    logarithmic()?;
    triangles()?;
    missing()?;
    holes()?;
    Ok(())
}

fn logarithmic() -> contour::Result<()> {
    // example:logarithmic
    let axis = vec![1., 10., 100.];
    let mut grid = Engine::grid(3, 3, axis.clone(), axis)?;
    let z = [0., 1., 2.].repeat(3);
    let out = grid.contours(&z, &[0.5, 1.5], Layers::Lines)?;
    println!("Crossings: {:?}", out.lines);
    // end-example
    assert_eq!(out.paths, [0, 3, 6]);
    assert_eq!(
        out.lines,
        [
            [5.5, 100.],
            [5.5, 10.],
            [5.5, 1.],
            [55., 100.],
            [55., 10.],
            [55., 1.],
        ]
    );
    Ok(())
}

fn reuse() -> contour::Result<()> {
    // example:reuse
    let mut grid = Engine::grid(2, 2, vec![0., 1.], vec![0., 1.])?;
    let first = grid.contours(&[0., 1., 0., 1.], &[0.5], Layers::Lines)?;
    let saved = first.lines.clone();
    let next = grid.contours(&[0., 0., 1., 1.], &[0.5], Layers::Lines)?;
    println!("Before: {saved:?}\nAfter: {:?}", next.lines);
    // end-example
    assert_eq!(saved, [[0.5, 1.], [0.5, 0.]]);
    assert_eq!(next.lines, [[0., 0.5], [1., 0.5]]);
    Ok(())
}

fn triangles() -> contour::Result<()> {
    // example:triangles
    let mut mesh = Engine::triangulation(
        vec![0., 2., 0., 3.],
        vec![0., 0., 1., 2.],
        vec![[0, 1, 3], [0, 3, 2]],
        None,
    )?;
    let out = mesh.contours(&[0., 1., 0., 1.], &[0.25, 0.75], Layers::Both)?;
    for path in out.paths.windows(2) {
        println!("Line: {:?}", &out.lines[path[0] as usize..path[1] as usize]);
    }
    // end-example
    assert_eq!(out.paths, [0, 3, 6]);
    assert_eq!(out.rings, [0, 7]);
    Ok(())
}

fn missing() -> contour::Result<()> {
    // example:missing
    let mut grid = Engine::grid(2, 2, vec![0., 1.], vec![0., 1.])?;
    let out = grid.contours(&[0., 1., 0., f64::NAN], &[0.5], Layers::Lines)?;
    println!("Clipped line: {:?}", out.lines);
    // end-example
    assert_eq!(out.lines, [[0.5, 0.5], [0.5, 0.]]);
    Ok(())
}

fn holes() -> contour::Result<()> {
    // example:holes
    let axis = vec![0., 1., 2., 3., 4.];
    let mut grid = Engine::grid(5, 5, axis.clone(), axis)?;
    let mut samples = [1.; 25];
    samples[12] = f64::NAN;
    let out = grid.contours(&samples, &[0., 2.], Layers::Fills)?;
    for polygon in out.polygons.windows(2) {
        for ring in polygon[0]..polygon[1] {
            let start = out.rings[ring as usize] as usize;
            let end = out.rings[ring as usize + 1] as usize;
            let kind = if ring == polygon[0] {
                "exterior"
            } else {
                "hole"
            };
            println!("{kind}: {:?}", &out.fills[start..end]);
        }
    }
    // end-example
    assert_eq!(out.bands, [0, 1]);
    assert_eq!(out.polygons, [0, 2]);
    assert_eq!(out.rings.len(), 3);
    let hole = &out.fills[out.rings[1] as usize..out.rings[2] as usize];
    assert_eq!(hole.len(), 5);
    assert_eq!(hole.first(), hole.last());
    Ok(())
}
