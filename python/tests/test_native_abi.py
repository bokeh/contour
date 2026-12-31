import ctypes as ct
import sys
from importlib import import_module
from types import SimpleNamespace

import numpy as np
import pytest
from bokeh_contour import ContourError, native
from test_engine import CUTS, FIELD, requires_threads, square


@pytest.mark.parametrize("version", (None, 0, 2))
def test_incompatible_native_library(monkeypatch, version):
    # No engine symbols are available until the ABI check succeeds.
    library = SimpleNamespace()
    if version is not None:
        library.contour_abi_version = lambda: version
    monkeypatch.setattr(ct, "CDLL", lambda path: library)
    monkeypatch.delitem(sys.modules, "bokeh_contour.native", raising=False)

    found = "unversioned" if version is None else str(version)
    with pytest.raises(ImportError, match=f"native ABI 1, found {found}"):
        import_module("bokeh_contour.native")


def test_cannot_borrow_strided_buffer():
    with pytest.raises(ValueError, match="contiguous"):
        native.Buffer.borrow(np.arange(6.0)[::2])


@requires_threads
def test_native_panic_takes_priority_and_retires_all_workers(monkeypatch):
    compute = native.NativeWorker.compute
    workers = set()

    def fail(worker, z, cuts, flags):
        workers.add(worker)
        # Select the failure by block, independent of thread scheduling.
        if cuts[0] == CUTS[0]:
            raise ContourError(-9)
        return compute(worker, z, cuts, flags)

    with square(threads=2) as engine:
        # Rust reports a caught panic as -127. Keep calls on closed handles
        # away from the real library even if a guard regresses.
        library = SimpleNamespace(contour_run=lambda *_: -127)
        monkeypatch.setattr(native, "_lib", library)
        monkeypatch.setattr(native.NativeWorker, "compute", fail)
        with pytest.raises(RuntimeError, match="kernel panicked"):
            engine.contours(FIELD, CUTS)
        with pytest.raises(RuntimeError, match="engine is closed"):
            engine.contours(FIELD, CUTS)

        assert len(workers) == 2
        for worker in workers:
            with pytest.raises(RuntimeError, match="worker is closed"):
                worker.fork()
            with pytest.raises(RuntimeError, match="worker is closed"):
                compute(worker, np.asarray(FIELD), np.asarray(CUTS), 3)
