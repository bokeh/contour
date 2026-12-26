"""Development host for parity checks and benchmarks against the standalone Wasm."""

from math import prod
from pathlib import Path

import numpy as np
import wasmtime as wt
from bokeh_contour import ContourError, Engine, Output

_WASM = (
    Path(__file__).resolve().parents[1]
    / "target/wasm32-unknown-unknown/release/contour.wasm"
)
_RUNTIME = wt.Engine()
_MODULE = wt.Module(_RUNTIME, _WASM.read_bytes())


class WasmEngine(Engine):
    """Reuse Python input validation, work partitioning and output assembly."""

    def _make_workers(self, x, y, faces, mask, threads):
        return [
            WasmWorker(self._shape, x, y, faces, mask, self._limits)
            for _ in range(threads)
        ]

    @property
    def memory_bytes(self):
        """Total capacity of the workers' linear memories."""
        with self._lock:
            return sum(w.memory.data_len(w.store) for w in self._workers)


def _address(ptr):
    if ptr <= 0:
        raise ContourError(ptr)
    return ptr


def _write(buffer, ptr, array):
    np.frombuffer(buffer, array.dtype, array.size, ptr)[:] = array.ravel()


class WasmWorker:
    """One private store. Its output views expire at the next mutation."""

    def __init__(self, shape, x, y, faces, mask, limits):
        self.store = store = wt.Store(_RUNTIME)
        api = wt.Instance(store, _MODULE, ()).exports(store)
        if api["abi_version"](store) != 1:
            raise RuntimeError("Expected Contour ABI v1")
        self.memory = api["memory"]
        self.levels = api["levels"]
        self.run = api["run"]
        api["set_limits"](store, *limits)
        nx, nt = (shape[1], 0) if faces is None else (0, len(faces))
        ptr = _address(api["setup"](store, prod(shape), nx, nt, x.size, y.size))
        buf = self.memory.get_buffer_ptr(store)
        xp, yp, self.zp, tp, mp = np.frombuffer(buf, "<u4", 5, ptr).tolist()
        _write(buf, xp, x)
        _write(buf, yp, y)
        if faces is not None:
            _write(buf, tp, faces)
        if mask is not None:
            _write(buf, mp, mask)

    def compute(self, z, cuts, flags):
        ptr = _address(self.levels(self.store, len(cuts)))
        buf = self.memory.get_buffer_ptr(self.store)
        _write(buf, ptr, cuts)
        _write(buf, self.zp, z)
        ptr = _address(self.run(self.store, flags))
        # run can grow memory and invalidate every earlier view.
        buf = self.memory.get_buffer_ptr(self.store)
        pairs = np.frombuffer(buf, "<u4", 14, ptr).reshape(7, 2).tolist()
        return Output(
            *(
                np.frombuffer(buf, ("<f8", 2) if i in (0, 3) else "<u4", n, p)
                for i, (p, n) in enumerate(pairs)
            )
        )

    def close(self):
        self.store.close()
