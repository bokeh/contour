"""NumPy interface to the Bokeh Contour library."""

from __future__ import annotations

import sys
from collections.abc import Sequence
from concurrent.futures import Future, ThreadPoolExecutor, wait
from math import prod
from operator import index
from threading import Lock
from types import TracebackType
from typing import Any, Literal, NamedTuple, Protocol, Self, TypeAlias, TypeGuard, cast

import numpy as np
from numpy.typing import ArrayLike, NDArray

from . import errors

__all__ = ("ContourError", "Coordinates", "Engine", "Limits", "Offsets", "Output")

_FLAGS = {"lines": 1, "fills": 2, "both": 3}


class ContourError(ValueError):
    """Kernel error with the negative code from ABI v1."""

    code: int

    def __init__(self, code: int) -> None:
        self.code = code
        super().__init__(errors.MESSAGES.get(code, f"Contour kernel error {code}"))

    def __reduce__(self) -> tuple[type[Self], tuple[int], dict[str, Any]]:
        # BaseException would pass the formatted message back as the code.
        return type(self), (self.code,), self.__dict__


class Limits(NamedTuple):
    """Threshold and output limits per call, intermediate edge limit per worker."""

    max_vertices: int = 2_000_000
    max_edges: int = 4_000_000
    max_levels: int = 65_536


_DEFAULT_LIMITS = Limits()


Coordinates: TypeAlias = np.ndarray[tuple[int, Literal[2]], np.dtype[np.float64]]
Offsets: TypeAlias = np.ndarray[tuple[int], np.dtype[np.uint32]]


class Output(NamedTuple):
    """Owned (n, 2) coordinates and nested half-open offsets in ABI order."""

    lines: Coordinates
    paths: Offsets
    levels: Offsets
    fills: Coordinates
    rings: Offsets
    polygons: Offsets
    bands: Offsets


def _is_sequence(values: ArrayLike) -> TypeGuard[Sequence[ArrayLike]]:
    return isinstance(values, (list, tuple))


def _masked_rows(values: Sequence[ArrayLike]) -> Sequence[ArrayLike]:
    # Stack from the inside out. NumPy would otherwise try to turn a
    # masked integer inside a row into a Python int before seeing its mask.
    rows = None
    for i, row in enumerate(values):
        if _is_sequence(row) and any(map(np.ma.isMaskedArray, row)):
            if rows is None:
                rows = list(values)
            rows[i] = np.ma.stack(row)
    return values if rows is None else rows


def _numeric(
    values: ArrayLike, kinds: str = "iuf", *, samples: bool = False
) -> NDArray[np.generic]:
    if _is_sequence(values):
        rows = _masked_rows(values)
        if any(map(np.ma.isMaskedArray, rows)):
            values = np.ma.stack(rows)
    array = np.asarray(values)
    if array.dtype.kind not in kinds:
        raise TypeError("Invalid numeric input type")
    if np.ma.is_masked(values):
        if not samples:
            raise ValueError("Only z may have masked entries")
        return np.ma.asarray(values, dtype="<f8").filled(np.nan)
    return array


def _check_copy_inputs(value: object) -> None:
    if not isinstance(value, (bool, np.bool_)):
        raise TypeError("copy_inputs must be a boolean")


def _doubles(
    values: ArrayLike, *, samples: bool = False, copy: bool = False
) -> NDArray[np.float64]:
    array = _numeric(values, samples=samples)
    if copy:
        return np.array(array, dtype="<f8", order="C", copy=True)
    # A C-contiguous view can still start at an unaligned byte offset.
    return np.require(array, dtype="<f8", requirements=("C", "A"))


def _offsets(groups: Sequence[Offsets]) -> Offsets:
    # Each group includes its initial offset, possibly nonzero after trimming.
    result = np.empty(1 + sum(len(g) - 1 for g in groups), dtype=np.uint32)
    result[0] = 0
    pos = 0
    for group in groups:
        end = pos + len(group) - 1
        dest = result[pos + 1 : end + 1]
        np.subtract(group[1:], group[0], out=dest)
        dest += result[pos]
        pos = end
    return result


def _join(parts: list[Output], overlap: bool, max_vertices: int) -> Output:
    if overlap:
        # A shared endpoint contributes a band in each block but only one line level.
        for i in range(1, len(parts)):
            part = parts[i]
            path = part.levels[1]
            parts[i] = part._replace(
                lines=part.lines[part.paths[path] :],
                paths=part.paths[path:],
                levels=part.levels[1:],
            )
    if sum(len(p.lines) + len(p.fills) for p in parts) > max_vertices:
        raise ContourError(-9)
    return Output(
        lines=np.concatenate(tuple(p.lines for p in parts)),
        paths=_offsets(tuple(p.paths for p in parts)),
        levels=_offsets(tuple(p.levels for p in parts)),
        fills=np.concatenate(tuple(p.fills for p in parts)),
        rings=_offsets(tuple(p.rings for p in parts)),
        polygons=_offsets(tuple(p.polygons for p in parts)),
        bands=_offsets(tuple(p.bands for p in parts)),
    )


class _Worker(Protocol):
    def compute(
        self, z: NDArray[np.float64], cuts: NDArray[np.float64], flags: int
    ) -> Output: ...
    def close(self) -> None: ...


class Engine:
    """Reuse one fixed mesh. Construct with grid() or triangulation()."""

    @classmethod
    def grid(
        cls,
        x: ArrayLike,
        y: ArrayLike,
        *,
        threads: int = 1,
        limits: Limits = _DEFAULT_LIMITS,
    ) -> Self:
        """Copy column and row axes or row-major coordinate matrices."""
        x, y = _doubles(x), _doubles(y)
        if x.ndim not in (1, 2) or y.ndim not in (1, 2):
            raise ContourError(-8)
        shape = (y.shape[0], x.shape[-1])
        if min(shape) < 2 or any(a.ndim == 2 and a.shape != shape for a in (x, y)):
            raise ContourError(-8)
        return cls(shape, x, y, None, None, threads, limits)

    @classmethod
    def triangulation(
        cls,
        x: ArrayLike,
        y: ArrayLike,
        triangles: ArrayLike,
        *,
        mask: ArrayLike | None = None,
        threads: int = 1,
        limits: Limits = _DEFAULT_LIMITS,
    ) -> Self:
        """Copy vertex coordinates and zero-based (n, 3) connectivity."""
        x, y = _doubles(x), _doubles(y)
        faces = cast(NDArray[np.integer[Any]], _numeric(triangles, "iu"))
        if x.ndim != 1 or y.shape != x.shape or faces.ndim != 2 or faces.shape[1] != 3:
            raise ContourError(-8)
        if faces.size and (faces.min() < 0 or faces.max() >= x.size):
            raise ContourError(-2)
        excluded = None
        if mask is not None:
            values = _numeric(mask, "biu")
            if values.shape != (len(faces),):
                raise ContourError(-8)
            excluded = np.asarray(values != 0, dtype="u1", order="C")
        indices = np.require(faces, dtype="<u4", requirements=("C", "A"))
        return cls(x.shape, x, y, indices, excluded, threads, limits)

    def __init__(
        self,
        shape: tuple[int, ...],
        x: NDArray[np.float64],
        y: NDArray[np.float64],
        faces: NDArray[np.uint32] | None,
        mask: NDArray[np.uint8] | None,
        threads: int,
        limits: Limits,
    ) -> None:
        threads = index(threads)
        if threads < 1:
            raise ValueError("threads must be positive")
        if sys.platform == "emscripten" and threads > 1:
            raise ValueError("Pyodide supports threads=1 only")
        self._limits = Limits(*map(index, limits))
        if any(not 0 <= n <= 0xFFFFFFFF for n in self._limits):
            raise ValueError("Limits must fit unsigned 32-bit integers")
        if prod(shape) > 0xFFFFFFFF or (faces is not None and len(faces) > 0xFFFFFFFF):
            raise ContourError(-8)
        self._shape = shape
        self._lock = Lock()
        self._workers = self._make_workers(x, y, faces, mask, threads)
        self._pool = ThreadPoolExecutor(threads) if threads > 1 else None

    def _make_workers(
        self,
        x: NDArray[np.float64],
        y: NDArray[np.float64],
        faces: NDArray[np.uint32] | None,
        mask: NDArray[np.uint8] | None,
        threads: int,
    ) -> list[_Worker]:
        from .native import NativeWorker

        first = NativeWorker(self._shape, x, y, faces, mask, self._limits)
        workers: list[_Worker] = [first]
        workers.extend(first.fork() for _ in range(threads - 1))
        return workers

    def __enter__(self) -> Self:
        return self

    def __exit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        tb: TracebackType | None,
    ) -> None:
        self.close()

    def close(self) -> None:
        """Wait for active work and release all workers and threads."""
        with self._lock:
            self._shutdown()

    def _shutdown(self) -> None:
        if self._pool is not None:
            self._pool.shutdown()
        for worker in self._workers:
            worker.close()
        self._workers.clear()

    def contours(
        self,
        z: ArrayLike,
        levels: ArrayLike,
        layers: Literal["lines", "fills", "both"] = "both",
        *,
        copy_inputs: bool | np.bool_ = False,
    ) -> Output:
        """Extract one field. Keep inputs unchanged until this call returns.

        With copy_inputs=True all workers read private copies of z and levels.
        Synchronize writers while the copies are made.
        """
        _check_copy_inputs(copy_inputs)
        copy = bool(copy_inputs)
        flags = _FLAGS.get(layers)
        cuts = _doubles(levels, copy=copy)
        if cuts.size > self._limits.max_levels:
            raise ContourError(-11)
        if (
            not flags
            or cuts.ndim != 1
            or not cuts.size
            or (flags == 2 and cuts.size == 1)
            or np.isnan(cuts).any()
            or not np.all(cuts[1:] > cuts[:-1])
        ):
            raise ContourError(-7)
        z = _doubles(z, samples=True, copy=copy)
        if z.shape != self._shape:
            raise ContourError(-8)

        # Serialize reuse through the final copy so no worker can overwrite borrowed views.
        with self._lock:
            if not self._workers:
                raise RuntimeError("Contour engine is closed")
            try:
                return self._compute(z, cuts, flags)
            except ContourError:
                raise
            except BaseException:
                # Drain any in-flight work before releasing a failed worker.
                self._shutdown()
                raise

    def _compute(
        self, z: NDArray[np.float64], cuts: NDArray[np.float64], flags: int
    ) -> Output:
        overlap = int(flags != 1 and len(cuts) > 1)
        units = len(cuts) - overlap
        count = min(units, len(self._workers))
        if count == 1:
            part = self._workers[0].compute(z, cuts, flags)
            return Output(
                part.lines.copy(),
                part.paths.copy(),
                part.levels.copy(),
                part.fills.copy(),
                part.rings.copy(),
                part.polygons.copy(),
                part.bands.copy(),
            )

        assert self._pool is not None
        futures: list[Future[Output]] = []
        for i in range(count):
            block = cuts[i * units // count : (i + 1) * units // count + overlap]
            futures.append(self._pool.submit(self._workers[i].compute, z, block, flags))
        wait(futures)
        # A recoverable error in an earlier block must not hide a later worker failure.
        for future in futures:
            error = future.exception()
            if error is not None and not isinstance(error, ContourError):
                raise error
        parts = [future.result() for future in futures]
        return _join(parts, flags == 3, self._limits.max_vertices)
