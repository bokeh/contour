import gc
import weakref
from threading import Barrier, get_ident

import numpy as np
import pytest
from bokeh_contour import ContourError, Engine, Limits
from bokeh_contour.native import Buffer, NativeWorker
from test_engine import misaligned, requires_threads, same, worker_counts

CUTS = np.linspace(-3.0, 3.0, 9)
X = np.arange(31.0)
Z = np.sin(X[None, :]) + np.cos(X[:, None])


@requires_threads
def test_native_workers_fork_one_mesh(monkeypatch):
    parents = []
    fork = NativeWorker.fork

    def record(worker):
        parents.append(worker)
        return fork(worker)

    monkeypatch.setattr(NativeWorker, "fork", record)
    mesh = ((0, 2, 0, 3), (0, 0, 1, 2), ((0, 1, 3), (0, 3, 2)))
    with (
        Engine.triangulation(*mesh, threads=4) as parallel,
        Engine.triangulation(*mesh) as serial,
    ):
        for z in ((0, 1, 0, 1), (0, 1, np.nan, 1)):
            same(parallel.contours(z, CUTS), serial.contours(z, CUTS))
    assert len(parents) == 3
    assert len(set(parents)) == 1


@pytest.mark.parametrize(
    "layout", ("aligned", "readonly", "strided", "endian", "unaligned", "masked")
)
@pytest.mark.parametrize("copy_inputs", (False, True))
@worker_counts(4)
def test_single_input_pointer_at_ctypes_boundary(
    monkeypatch, layout, copy_inputs, threads
):
    z = Z.copy()
    if layout == "readonly":
        z.setflags(write=False)
    if layout == "strided":
        z = z.T
    if layout == "endian":
        z = z.astype(">f8")
    if layout == "unaligned":
        z = misaligned(z, "f8")
    if layout == "masked":
        z = np.ma.array(z, mask=z < -0.3)
    with Engine.grid(X, X, threads=threads) as engine:
        real = Buffer.borrow
        seen = {}
        dispatch = Barrier(threads, timeout=15)

        def record(cls, array):
            result = real(array)
            if array is not None and array.size == Z.size:
                seen[get_ident()] = result.data
                dispatch.wait()
            else:
                # Each worker sees a slice of the same threshold array.
                assert np.shares_memory(array, CUTS) == (not copy_inputs)
            return result

        with monkeypatch.context() as m:
            m.setattr(Buffer, "borrow", classmethod(record))
            actual = engine.contours(z, CUTS, copy_inputs=copy_inputs)
        assert len(seen) == threads and len(set(seen.values())) == 1
        address = next(iter(seen.values()))
        borrowed = not copy_inputs and layout in ("aligned", "readonly")
        assert (address == z.ctypes.data) == borrowed
        with Engine.grid(X, X, threads=threads) as ref:
            canonical = np.array(
                np.ma.filled(z, np.nan), order="C", dtype="f8", copy=True
            )
            same(actual, ref.contours(canonical, CUTS))


def test_private_mesh_inputs_survive_changes_before_native_call(monkeypatch):
    z = np.array((0.0, 1.0, 0.0))
    levels = np.array((0.25, 0.75))
    compute = NativeWorker.compute

    def overwrite_originals(worker, samples, cuts, flags):
        # Exercise the handoff deterministically, without a concurrent writer.
        z.fill(0)
        levels[:] = (2, 3)
        return compute(worker, samples, cuts, flags)

    with Engine.triangulation((0, 1, 0), (0, 0, 1), ((0, 1, 2),)) as mesh:
        expected = mesh.contours(z, levels)
        monkeypatch.setattr(NativeWorker, "compute", overwrite_originals)
        same(mesh.contours(z, levels, copy_inputs=True), expected)


def test_copy_inputs_requires_a_boolean_keyword():
    with Engine.grid(X, X) as grid:
        with pytest.raises(TypeError):
            grid.contours(Z, CUTS, "both", True)
        with pytest.raises(TypeError, match="copy_inputs"):
            grid.contours(Z, CUTS, copy_inputs="false")


@worker_counts(4)
def test_reuse_after_in_place_update_and_release(threads):
    with Engine.grid(X, X, threads=threads) as e:
        z = Z.copy()
        ref = weakref.ref(z)
        first = e.contours(z, CUTS)
        z[:] = -Z
        second = e.contours(z, CUTS)
        assert not np.array_equal(first.lines, second.lines)
        z[1:4, 1:4] = np.nan
        third = e.contours(z, CUTS)
        del z
        # Drain executor tasks before checking Python object lifetimes.
        e.close()
        gc.collect()
        assert ref() is None
        with Engine.grid(X, X, threads=threads) as other:
            same(first, other.contours(Z, CUTS))
            same(second, other.contours(-Z, CUTS))
            data = -Z
            data[1:4, 1:4] = np.nan
            same(third, other.contours(data, CUTS))


@worker_counts(4)
def test_recover_after_failure_with_same_storage(threads):
    with Engine.grid(X, X, threads=threads, limits=Limits(max_vertices=1)) as e:
        z = Z.copy()
        with pytest.raises(ContourError) as exc:
            e.contours(z, CUTS)
        assert exc.value.code == -9
        z.fill(10.0)
        out = e.contours(z, CUTS)
        assert not out.lines.size and not out.fills.size
