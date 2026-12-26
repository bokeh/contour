"""Private bindings to native/src/lib.rs. All results borrow worker storage."""

from __future__ import annotations

import ctypes as ct
import sys
from pathlib import Path
from typing import TYPE_CHECKING, Self, cast
from weakref import finalize

import numpy as np
from numpy.typing import NDArray

from . import ContourError, Coordinates, Limits, Offsets, Output


class Buffer(ct.Structure):
    _fields_ = (("data", ct.c_void_p), ("nbytes", ct.c_size_t))

    if TYPE_CHECKING:
        data: int | None
        nbytes: int

    @classmethod
    def borrow(cls, array: NDArray[np.generic] | None) -> Self:
        # Callers keep the aligned, contiguous NumPy arrays alive across the call.
        if array is None:
            return cls()
        if not array.flags.c_contiguous:
            raise ValueError("Native inputs must be contiguous")
        return cls(array.ctypes.data, array.nbytes)

    def raw(self) -> ct.Array[ct.c_ubyte]:
        # Output pointers come from Rust slices, including for empty slices.
        assert self.data is not None
        return (ct.c_ubyte * self.nbytes).from_address(self.data)

    def coordinates(self) -> Coordinates:
        # NumPy expands the subarray dtype into a second axis at runtime.
        return cast(Coordinates, np.frombuffer(self.raw(), dtype=("<f8", 2)))

    def offsets(self) -> Offsets:
        return np.frombuffer(self.raw(), dtype="<u4")


_ABI_VERSION = 1
_NAME = {
    "win32": "contour_ctypes.dll",
    "darwin": "libcontour_ctypes.dylib",
    "linux": "libcontour_ctypes.so",
    "emscripten": "libcontour_ctypes.so",
}[sys.platform]


def _load_library() -> ct.CDLL:
    lib = ct.CDLL(str(Path(__file__).with_name(_NAME)))
    version = getattr(lib, "contour_abi_version", None)
    actual: int | str
    if version is None:
        actual = "unversioned"
    else:
        version.argtypes = ()
        version.restype = ct.c_uint32
        actual = int(version())
    if actual != _ABI_VERSION:
        raise ImportError(
            f"bokeh-contour requires native ABI {_ABI_VERSION}, found {actual}. "
            "Reinstall bokeh-contour."
        )
    return lib


# CDLL releases the GIL. Only the worker owning the handle may enter Rust.
_lib = _load_library()
_lib.contour_create.argtypes = (
    ct.c_size_t,
    ct.c_size_t,
    ct.POINTER(Buffer),
    ct.c_size_t,
    ct.c_size_t,
    ct.c_size_t,
    ct.POINTER(ct.c_void_p),
)
_lib.contour_create.restype = ct.c_int32
_lib.contour_fork.argtypes = (ct.c_void_p, ct.POINTER(ct.c_void_p))
_lib.contour_fork.restype = ct.c_int32
_lib.contour_run.argtypes = (
    ct.c_void_p,
    ct.POINTER(Buffer),
    ct.c_int32,
    ct.POINTER(Buffer),
)
_lib.contour_run.restype = ct.c_int32
_lib.contour_destroy.argtypes = (ct.c_void_p,)
_lib.contour_destroy.restype = None


def _check(code: int) -> None:
    if code == -127:
        raise RuntimeError("Native contour kernel panicked")
    if code:
        raise ContourError(code)


class NativeWorker:
    def __init__(
        self,
        shape: tuple[int, ...],
        x: NDArray[np.float64],
        y: NDArray[np.float64],
        faces: NDArray[np.uint32] | None,
        mask: NDArray[np.uint8] | None,
        limits: Limits,
    ) -> None:
        nx, ny = shape[::-1] if faces is None else (0, 0)
        inputs = (Buffer * 4)(*(Buffer.borrow(a) for a in (x, y, faces, mask)))
        self._handle = ct.c_void_p()
        _check(_lib.contour_create(nx, ny, inputs, *limits, ct.byref(self._handle)))
        self._own()

    def fork(self) -> NativeWorker:
        if not self._finalizer.alive:
            raise RuntimeError("Native worker is closed")
        worker = NativeWorker.__new__(NativeWorker)
        worker._handle = ct.c_void_p()
        _check(_lib.contour_fork(self._handle, ct.byref(worker._handle)))
        worker._own()
        return worker

    def _own(self) -> None:
        self._finalizer = finalize(self, _lib.contour_destroy, self._handle)
        # At interpreter shutdown a daemon thread could still be using this handle.
        self._finalizer.atexit = False

    def close(self) -> None:
        self._finalizer()

    def compute(
        self, z: NDArray[np.float64], cuts: NDArray[np.float64], flags: int
    ) -> Output:
        if not self._finalizer.alive:
            raise RuntimeError("Native worker is closed")
        inputs = (Buffer * 2)(Buffer.borrow(z), Buffer.borrow(cuts))
        out = (Buffer * 7)()
        _check(_lib.contour_run(self._handle, inputs, flags, out))
        return Output(
            lines=out[0].coordinates(),
            paths=out[1].offsets(),
            levels=out[2].offsets(),
            fills=out[3].coordinates(),
            rings=out[4].offsets(),
            polygons=out[5].offsets(),
            bands=out[6].offsets(),
        )
