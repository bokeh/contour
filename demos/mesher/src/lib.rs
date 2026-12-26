//! Browser-only bridge to the same graded plate used by the native demo.

#[path = "../../src/graded.rs"]
pub mod graded;

use contour::Point;
use contour_tools::Plate;

/// Match the browser's source bounds and use its fixed mesh density.
pub fn mesh(source: Point) -> Option<Plate> {
    let [x, y] = source;
    if !x.is_finite() || !y.is_finite() || x.abs() > 49. || y.abs() > 34. || x.hypot(y) < 9. {
        return None;
    }
    Some(graded::thermal_plate(62, source))
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::*;
    use std::cell::RefCell;

    thread_local! {
        static MESH: RefCell<Option<Plate>> = const { RefCell::new(None) };
        static DESCRIPTOR: RefCell<[u32; 6]> = const { RefCell::new([0; 6]) };
    }

    // Demo protocol: three address/count pairs, invalidated by the next call.
    // Zero rejects an invalid source without replacing the previous mesh.
    #[no_mangle]
    pub extern "C" fn remesh(x: f64, y: f64) -> u32 {
        let Some(plate) = mesh([x, y]) else {
            return 0;
        };
        MESH.with(|mesh| {
            let mut mesh = mesh.borrow_mut();
            *mesh = Some(plate);
            let plate = mesh.as_ref().unwrap();
            DESCRIPTOR.with(|descriptor| {
                let mut descriptor = descriptor.borrow_mut();
                *descriptor = [
                    plate.x.as_ptr() as u32,
                    plate.x.len() as u32,
                    plate.y.as_ptr() as u32,
                    plate.y.len() as u32,
                    plate.faces.as_ptr() as u32,
                    plate.faces.len() as u32,
                ];
                descriptor.as_ptr() as u32
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_bounds_match_browser_controls() {
        for point in [
            [f64::NAN, 10.],
            [10., f64::INFINITY],
            [0., 0.],
            [50., 10.],
            [10., 35.],
        ] {
            assert!(mesh(point).is_none());
        }
        for point in [[18., 10.], [9., 0.], [49., 34.], [-49., -34.]] {
            assert!(mesh(point).is_some());
        }
    }

    #[test]
    fn refinement_follows_the_source() {
        let original = mesh([18., 10.]).unwrap();
        let moved = mesh([-35., 20.]).unwrap();
        let nearby = |plate: &Plate| {
            plate
                .x
                .iter()
                .zip(&plate.y)
                .filter(|&(x, y)| (x + 35.).hypot(y - 20.) < 4.)
                .count()
        };
        assert!(nearby(&moved) > nearby(&original));
        assert_eq!(original.x.len(), original.y.len());
        assert_eq!(moved.x.len(), moved.y.len());
    }
}
