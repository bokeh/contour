//! Byte-oriented host interface. A pointer is valid until the next mutating call.
use super::{valid_shape, Engine, Error, Layers, Limits};
use std::cell::RefCell;

// SAFETY: These names are unique in the standalone, import-free module built
// with wasm-abi. Rust wasm32 dependents can disable that default feature.
// Only wasm32 needs unmangled exports. Native tests compile the same bodies
// with unsafe code forbidden, including these entry points.
#[cfg_attr(target_arch = "wasm32", expect(unsafe_code), unsafe(no_mangle))]
pub extern "C" fn abi_version() -> u32 {
    1
}

// Each WebAssembly instance owns its own synchronous generator. Calls
// borrow it for one operation. No input, output or state is shared across
// instances, and the module has no runtime imports.
thread_local! {
    pub(super) static ENGINE: RefCell<Engine> = RefCell::new(Engine::default());
}

#[cfg_attr(target_arch = "wasm32", expect(unsafe_code), unsafe(no_mangle))]
pub extern "C" fn set_limits(max_vertices: usize, max_edges: usize, max_levels: usize) {
    ENGINE.with_borrow_mut(|s| {
        s.set_limits(Limits {
            max_vertices,
            max_edges,
            max_levels,
        })
    });
}

// Host protocol for the two adapters
//
// 1. Call setup to reserve inputs. Copy x, y, indices and mask into the
//    returned buffers. Save their addresses before run rewrites the descriptor.
// 2. Call levels, write the thresholds and z, then call run. Repeat this
//    step for new values on the same mesh. A new mesh requires setup again.
// 3. Read the output descriptor and copy geometry before calling back into
//    the module. A growing memory can detach old JavaScript typed arrays.
//    Both adapters reacquire their views after calls that can allocate.
//
// Negative return codes for setup and run map to the same host errors
// in both adapters. The host assumes all returned signed
// descriptor addresses fit in the positive i32 range.
// nx == 0 selects triangles. Otherwise nx is the row stride of the grid.
#[cfg_attr(target_arch = "wasm32", expect(unsafe_code), unsafe(no_mangle))]
pub extern "C" fn setup(n: usize, nx: usize, nt: usize, lx: usize, ly: usize) -> i32 {
    if !valid_shape(n, nx, nt, lx, ly) {
        return Error::InvalidShape.code();
    }
    ENGINE.with_borrow_mut(|s| {
        s.mesh.invalidate();
        let v = &mut s.input;
        v.nx = nx;
        v.x.resize(lx, 0.);
        v.y.resize(ly, 0.);
        v.z.resize(n, 0.);
        v.faces.resize(nt, [0; 3]);
        v.mask.resize(nt, 0);
        v.mask.fill(0);
        // The host writes x, y and z as f64, faces as three u32 vertex
        // indices each and the optional face mask as one byte per face.
        // An omitted mask is all zero, even after a previous masked input.
        s.descriptor[..5].copy_from_slice(&[
            v.x.as_mut_ptr() as u32,
            v.y.as_mut_ptr() as u32,
            v.z.as_mut_ptr() as u32,
            v.faces.as_mut_ptr() as u32,
            v.mask.as_mut_ptr() as u32,
        ]);
        s.descriptor.as_ptr() as i32
    })
}

// Threshold count can change independently of mesh size. Return the
// current byte address every time because resizing can move the array.
#[cfg_attr(target_arch = "wasm32", expect(unsafe_code), unsafe(no_mangle))]
pub extern "C" fn levels(n: usize) -> i32 {
    ENGINE.with_borrow_mut(|s| {
        if let Err(error) = s.limits.check_levels(n) {
            return error.code();
        }
        s.input.levels.resize(n, 0.);
        s.input.levels.as_mut_ptr() as i32
    })
}

// Bit 0 requests line geometry. Bit 1 requests filled polygons. The result
// descriptor is valid only after success and until the next mutation.
#[cfg_attr(target_arch = "wasm32", expect(unsafe_code), unsafe(no_mangle))]
pub extern "C" fn run(flags: u32) -> i32 {
    let layers = match flags {
        1 => Layers::Lines,
        2 => Layers::Fills,
        3 => Layers::Both,
        _ => return Error::InvalidLevels.code(),
    };
    ENGINE.with_borrow_mut(|s| match s.compute(layers) {
        Ok(()) => {
            let o = &s.output;
            // Each pair is a byte address in linear memory and an element
            // count. Coordinates count points, each holding two doubles.
            // All other buffers contain u32 offsets. Assemble the descriptor
            // last because pushes can relocate a vector's backing storage.
            s.descriptor = [
                o.lines.as_ptr() as u32,
                o.lines.len() as u32,
                o.paths.as_ptr() as u32,
                o.paths.len() as u32,
                o.levels.as_ptr() as u32,
                o.levels.len() as u32,
                o.fills.as_ptr() as u32,
                o.fills.len() as u32,
                o.rings.as_ptr() as u32,
                o.rings.len() as u32,
                o.polygons.as_ptr() as u32,
                o.polygons.len() as u32,
                o.bands.as_ptr() as u32,
                o.bands.len() as u32,
            ];
            s.descriptor.as_ptr() as i32
        }
        Err(error) => error.code(),
    })
}
