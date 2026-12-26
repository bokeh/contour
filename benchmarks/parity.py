"""Compare the installed Python wheel with the standalone Wasm module."""

import numpy as np
import pytest
import wasmtime
from bokeh_contour import ContourError, Engine, Limits

from benchmarks.wasm_host import WasmEngine
from python.tests.test_engine import (
    FIELD,
    check_owned_arrays_and_close,
    same,
    same_with_rotations,
)


@pytest.mark.parametrize("threads", (1, 4))
def test_wasm_owned_arrays_and_close(threads):
    grid = WasmEngine.grid((0, 1), (0, 1), threads=threads)
    assert grid.memory_bytes > 0
    check_owned_arrays_and_close(grid)
    assert grid.memory_bytes == 0


@pytest.mark.parametrize("vertices", (0, 2_000_000))
def test_memory_trap_discards_engine(vertices):
    # Even when the first block hits its vertex limit, the trap takes precedence.
    with WasmEngine.grid(
        (0, 1), (0, 1), threads=2, limits=Limits(max_vertices=vertices)
    ) as g:
        assert g.memory_bytes > 0
        g._workers[1].store.set_limits(memory_size=1)
        with pytest.raises(wasmtime.Trap):
            g.contours(FIELD, np.linspace(0, 1, 10000))
        assert g.memory_bytes == 0


@pytest.mark.parametrize("threads", (1, 2, 4))
@pytest.mark.parametrize("kind", ("grid", "triangles", "masked_triangles"))
def test_native_against_wasm(threads, kind):
    x, y = np.linspace(-1, 1, 20), np.linspace(-1, 1, 16)
    if kind == "grid":
        shape = (len(y), len(x))
    else:
        xx, yy = np.meshgrid(x, y)
        stride = len(x)
        i = np.arange(xx.size).reshape(xx.shape)[:-1, :-1].ravel()
        faces = np.vstack(
            (
                np.column_stack((i, i + 1, i + stride + 1)),
                np.column_stack((i, i + stride + 1, i + stride)),
            )
        )
        mask = np.arange(len(faces)) % 19 == 0 if kind == "masked_triangles" else None
        shape = (xx.size,)

    def create(cls, workers):
        if kind == "grid":
            return cls.grid(x, y, threads=workers)
        return cls.triangulation(
            xx.ravel(), yy.ravel(), faces, mask=mask, threads=workers
        )

    rng = np.random.default_rng(2026)
    cuts = np.linspace(-5, 5, 9)
    with (
        create(Engine, threads) as native,
        create(WasmEngine, threads) as wasm,
        create(WasmEngine, 1) as serial,
    ):
        for layers in ("both", "lines", "fills"):
            z = rng.normal(size=shape)
            z.ravel()[::31] = np.nan
            result = native.contours(z, cuts, layers)
            same(result, wasm.contours(z, cuts, layers))
            same_with_rotations(result, serial.contours(z, cuts, layers))
        for engine in (native, wasm):
            with pytest.raises(ContourError) as exc:
                engine.contours(z, (0, 0))
            assert exc.value.code == -7
        same(native.contours(-z, cuts), wasm.contours(-z, cuts))
