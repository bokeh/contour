//! Compare grid connectivity above and below the middle cell's saddle.
use contour::{Engine, Layers};

fn main() -> contour::Result<()> {
    let axis = vec![0., 1., 2., 3.];
    let mut grid = Engine::grid(4, 4, axis.clone(), axis)?;
    #[rustfmt::skip]
    let z = [
        0., 0., 0., 0.,
        0., 5., 1., 0.,
        0., 1., 5., 0.,
        0., 0., 0., 0.,
    ];
    for (level, paths) in [(4., 2), (3., 2), (2., 1)] {
        let out = grid.contours(&z, &[level], Layers::Lines)?;
        assert_eq!(out.paths.len() - 1, paths);
        println!("Level {level}: {paths} paths");
    }
    Ok(())
}
