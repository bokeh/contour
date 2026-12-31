//! Private C interface for the ctypes adapter. All allocations stay with their owner.
#![deny(unsafe_op_in_unsafe_fn)]
#![warn(missing_docs)]

use contour::{Engine, Error, Layers, Limits};
use std::ffi::c_void;
use std::mem::{size_of, size_of_val};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::slice;

/// Keep this query stable even when the rest of the private C ABI changes.
#[no_mangle]
pub extern "C" fn contour_abi_version() -> u32 {
    1
}

/// Borrowed address and byte length of a contiguous array.
#[repr(C)]
pub struct Buffer {
    data: *const c_void,
    bytes: usize,
}

impl Buffer {
    /// # Safety
    /// Nonempty inputs must occupy a single allocation containing initialized
    /// values of T. The caller keeps it live and immutable for the borrow.
    unsafe fn read<T>(&self) -> contour::Result<&[T]> {
        if self.bytes == 0 {
            return Ok(&[]);
        }
        let ptr = self.data.cast::<T>();
        if ptr.is_null()
            || !ptr.is_aligned()
            || self.bytes > isize::MAX as usize
            || !self.bytes.is_multiple_of(size_of::<T>())
        {
            return Err(Error::InvalidShape);
        }
        // SAFETY: The caller supplies the storage and lifetime. The checks above
        // establish non-nullness, alignment, whole elements and slice size.
        Ok(unsafe { slice::from_raw_parts(ptr, self.bytes / size_of::<T>()) })
    }

    fn view<T>(values: &[T]) -> Self {
        Self {
            data: values.as_ptr().cast(),
            bytes: size_of_val(values),
        }
    }
}

// Rust panics must not cross the C boundary. Python retires the engine on a panic.
fn status(f: impl FnOnce() -> contour::Result<()>) -> i32 {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(())) => 0,
        Ok(Err(error)) => error.code(),
        Err(_) => -127,
    }
}

/// # Safety
/// Provide four initialized descriptors and an independent writable handle slot.
/// Each nonempty buffer (f64 x and y, u32 face triples, u8 mask) must be in one
/// allocation and remain initialized, readable and unchanged until return.
#[no_mangle]
pub unsafe extern "C" fn contour_create(
    nx: usize,
    ny: usize,
    inputs: *const [Buffer; 4],
    max_vertices: usize,
    max_edges: usize,
    max_levels: usize,
    out: *mut *mut Engine,
) -> i32 {
    status(|| {
        // SAFETY: The caller supplies all four descriptors for the duration of creation.
        let [x, y, faces, mask] = unsafe { &*inputs };
        // SAFETY: Both coordinate buffers hold f64 values and are copied before return.
        let (x, y) = unsafe { (x.read::<f64>()?, y.read::<f64>()?) };
        let (x, y) = (x.to_vec(), y.to_vec());
        let mut engine = if nx != 0 {
            Engine::grid(nx, ny, x, y)?
        } else {
            // SAFETY: Mesh inputs are packed triples and optional bytes, also copied here.
            let (faces, mask) = unsafe { (faces.read::<[u32; 3]>()?, mask.read::<u8>()?) };
            Engine::triangulation(
                x,
                y,
                faces.to_vec(),
                (!mask.is_empty()).then(|| mask.to_vec()),
            )?
        };
        engine.set_limits(Limits {
            max_vertices,
            max_edges,
            max_levels,
        });
        // SAFETY: The independent output slot receives ownership of this new engine.
        unsafe { *out = Box::into_raw(Box::new(engine)) };
        Ok(())
    })
}

/// # Safety
/// The source must be live and exclusively borrowed during this call.
/// Supply an independent output slot for the new owned handle.
#[no_mangle]
pub unsafe extern "C" fn contour_fork(source: *mut Engine, out: *mut *mut Engine) -> i32 {
    status(|| {
        // SAFETY: The caller grants exclusive access to the live source until return.
        let worker = unsafe { &mut *source }.fork();
        // SAFETY: The output slot is writable and independent of the source.
        unsafe { *out = Box::into_raw(Box::new(worker)) };
        Ok(())
    })
}

/// # Safety
/// Exclusively borrow a live handle. Provide two valid input descriptors for
/// initialized f64 arrays, each in a single allocation and immutable during the
/// call. The seven writable output slots must be separate from the inputs and
/// engine. Stop using all output views before the next run or drop.
#[no_mangle]
pub unsafe extern "C" fn contour_run(
    handle: *mut Engine,
    inputs: *const [Buffer; 2],
    flags: i32,
    out: *mut [Buffer; 7],
) -> i32 {
    status(|| {
        let layers = match flags {
            1 => Layers::Lines,
            2 => Layers::Fills,
            3 => Layers::Both,
            _ => return Err(Error::InvalidLevels),
        };
        // SAFETY: The caller lends the descriptor pair and both f64 slices until return.
        let (z, cuts) = unsafe {
            let [z, cuts] = &*inputs;
            (z.read()?, cuts.read()?)
        };
        // SAFETY: This worker has exclusive use of the handle and its scratch buffers.
        let engine = unsafe { &mut *handle };
        let result = engine.contours(z, cuts, layers)?;
        // SAFETY: The caller reserves all seven slots and observes the engine's view lifetime.
        unsafe {
            *out = [
                Buffer::view(&result.lines),
                Buffer::view(&result.paths),
                Buffer::view(&result.levels),
                Buffer::view(&result.fills),
                Buffer::view(&result.rings),
                Buffer::view(&result.polygons),
                Buffer::view(&result.bands),
            ];
        }
        Ok(())
    })
}

/// # Safety
/// Release a handle returned by contour_create or contour_fork exactly once, after all uses end.
#[no_mangle]
pub unsafe extern "C" fn contour_destroy(handle: *mut Engine) {
    // SAFETY: Creation and fork transfer one Box per handle, reclaimed once by its owner.
    unsafe { drop(Box::from_raw(handle)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of};

    #[test]
    fn ctypes_abi_v1() {
        // Pin the signatures and descriptor layout expected by native.py.
        let _: extern "C" fn() -> u32 = contour_abi_version;
        let _: unsafe extern "C" fn(
            usize,
            usize,
            *const [Buffer; 4],
            usize,
            usize,
            usize,
            *mut *mut Engine,
        ) -> i32 = contour_create;
        let _: unsafe extern "C" fn(*mut Engine, *mut *mut Engine) -> i32 = contour_fork;
        let _: unsafe extern "C" fn(*mut Engine, *const [Buffer; 2], i32, *mut [Buffer; 7]) -> i32 =
            contour_run;
        let _: unsafe extern "C" fn(*mut Engine) = contour_destroy;

        assert_eq!(contour_abi_version(), 1);
        assert_eq!(offset_of!(Buffer, data), 0);
        assert_eq!(offset_of!(Buffer, bytes), size_of::<*const c_void>());
        assert_eq!(
            size_of::<Buffer>(),
            size_of::<*const c_void>() + size_of::<usize>()
        );
        assert_eq!(align_of::<Buffer>(), align_of::<*const c_void>());
    }

    #[test]
    fn rejects_partial_elements_and_handles_empty_buffers() {
        let mut buf = Buffer::view(&[1.0_f64, 2.0]);
        buf.bytes -= 1;
        // SAFETY: The shortened byte range is still within the original f64 array.
        assert_eq!(unsafe { buf.read::<f64>() }, Err(Error::InvalidShape));
        let empty = Buffer {
            data: std::ptr::null(),
            bytes: 0,
        };
        // SAFETY: A zero-length buffer needs no backing storage.
        assert!(unsafe { empty.read::<f64>() }.unwrap().is_empty());
    }

    #[test]
    fn invalid_triangulation_leaves_the_handle_empty() {
        let inputs = [
            Buffer::view(&[0.0_f64, 1., 0.]),
            Buffer::view(&[0.0_f64, 1.]),
            Buffer::view(&[[0_u32, 1, 2]]),
            Buffer::view::<u8>(&[]),
        ];
        let mut handle = std::ptr::null_mut();
        // SAFETY: The arrays are static and the handle slot is writable.
        // The coordinate lengths disagree, but each descriptor is valid.
        let status = unsafe { contour_create(0, 0, &inputs, 100, 100, 2, &mut handle) };
        assert_eq!(status, Error::InvalidShape.code());
        assert!(handle.is_null());
    }

    #[test]
    fn invalid_layer_flags_allow_a_valid_retry() {
        let mut engine = Engine::grid(2, 2, vec![0., 1.], vec![0., 1.]).unwrap();
        let inputs = [
            Buffer::view(&[0.0_f64, 1., 0., 1.]),
            Buffer::view(&[0.25_f64, 0.75]),
        ];
        let mut out = std::mem::MaybeUninit::uninit();
        // SAFETY: The inputs are static, each call borrows the engine exclusively,
        // and the output slots are writable and never read across calls.
        let mut run = |flags| unsafe { contour_run(&mut engine, &inputs, flags, out.as_mut_ptr()) };
        for flags in [0, 4, -1] {
            assert_eq!(run(flags), Error::InvalidLevels.code());
        }
        assert_eq!(run(3), 0);
    }

    #[test]
    fn distinguishes_panics_from_recoverable_errors() {
        assert_eq!(status(|| Err(Error::VertexLimit)), -9);
        assert_eq!(status(|| panic!("test panic")), -127);
    }
}
