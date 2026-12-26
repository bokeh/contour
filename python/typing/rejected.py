"""Each checker must report an unused ignore if a call becomes valid."""

# pyright: reportUnnecessaryTypeIgnoreComment=error

from bokeh_contour import Engine, Limits


def rejected_calls(grid: Engine) -> None:
    z = ((0, 1), (0, 1))
    levels = (0.5,)
    grid.contours(z, levels, "line")  # type: ignore[arg-type]  # ty: ignore[invalid-argument-type]
    grid.contours(z, levels, copy_inputs="false")  # type: ignore[arg-type]  # ty: ignore[invalid-argument-type]
    grid.contours(z, levels, copy_inputs=1)  # type: ignore[arg-type]  # ty: ignore[invalid-argument-type]
    grid.contours(z, levels, "lines", True)  # type: ignore[call-arg]  # ty: ignore[too-many-positional-arguments]
    grid.contours(z, levels, backend="wasm")  # type: ignore[call-arg]  # ty: ignore[unknown-argument]

    axis = (0, 1)
    Engine.grid(axis, axis, threads=1.5)  # type: ignore[arg-type]  # ty: ignore[invalid-argument-type]
    Engine.grid(axis, axis, limits=(1, 2, 3))  # type: ignore[arg-type]  # ty: ignore[invalid-argument-type]
    Limits(max_edges=2.5)  # type: ignore[arg-type]  # ty: ignore[invalid-argument-type]

    Engine.grid(axis, axis, backend="native")  # type: ignore[call-arg]  # ty: ignore[unknown-argument]
    x, y, faces = (0, 1, 0), (0, 0, 1), ((0, 1, 2),)
    Engine.triangulation(x, y, faces, backend="wasm")  # type: ignore[call-arg]  # ty: ignore[unknown-argument]
