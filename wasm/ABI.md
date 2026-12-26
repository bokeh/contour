# Contour binary interface v1

The WebAssembly module exposes ABI v1 for hosts that read and write its linear memory directly. One instance owns one mesh. Do not share mutable views between overlapping calls.

Function arguments and return values are 32-bit integers. The module exports its linear memory as `memory`. All byte addresses are relative to the start of that memory. Array elements are little-endian.

`setup`, `levels` and `run` return a positive signed 32-bit byte address or a negative error code. ABI v1 does not support a returned address at or above 2 GiB, even though addresses inside descriptors are unsigned 32-bit values.

1. Check that `abi_version()` returns 1 before allocating buffers.
2. Call `setup(n, nx, nt, lx, ly)`. For a grid, n is the number of samples, nx is the row width, nt is zero, and lx and ly are the axis lengths or n for full coordinate matrices. The grid must have nx ≥ 2, n divisible by nx and at least two rows. Grid samples and coordinate matrices are row-major, with the column index varying fastest. For triangles, nx is zero, nt is the number of faces, and lx and ly both equal n. Read five u32 byte addresses from the returned descriptor, in this order: x, y, z, triangle indices, face mask. Write x and y (f64), reserve the z address (n f64), write the triangle indices (3 × nt u32, zero-based) and optionally the mask (nt u8, initially zero). A nonzero mask byte excludes that face. Save the z address before `run` overwrites the descriptor. Reconfigure when coordinates, faces or mask change.
3. Call `levels(count)` and write count strictly increasing f64 values to the returned address. Infinite outer limits are allowed. Write z at its saved address. A nonfinite z marks a missing sample and removes its incident triangles. A grid cell missing one corner keeps the triangle formed by the other three. A zero-area remnant is omitted. The caller must ensure the surviving triangles form a nonoverlapping planar mesh. Corner masking on concave grid cells can violate this requirement and may report error -4. Use explicit triangles when their connectivity is needed to preserve a cutout. Coordinates must be finite even at missing samples. Call `run(flags)` with 1 for lines, 2 for bands or 3 for both. One threshold can only produce lines. Repeat with new values or thresholds for the same mesh. Changing sample validity rebuilds the topology.
4. Copy the result before the next mutation. Every call that allocates may invalidate host memory views. Reacquire them after the call. Successful run returns a descriptor containing seven pairs of u32 values. Each pair gives a byte address and an element count in the following order.

| Index | Buffer | Element |
| --- | --- | --- |
| 0 | lines | [x, y] f64 pair |
| 1 | paths | u32 offset into lines |
| 2 | levels | u32 offset into paths |
| 3 | fills | [x, y] f64 pair |
| 4 | rings | u32 offset into fills |
| 5 | polygons | u32 offset into rings |
| 6 | bands | u32 offset into polygons |

Offsets begin at zero. Consecutive entries delimit a half-open span. Equal offsets preserve empty levels and bands. Omitted layers have no points and a single zero for each offset array. The first ring of a polygon is its counterclockwise exterior, then come its clockwise holes. Rings repeat the initial point. Higher values are on the left of an ordinary directed isoline. At exact-level contacts or plateaus, merged paths can contain segments in either direction. Band i contains levels[i] < z ≤ levels[i+1].

## Limits

Optionally call `set_limits(max_vertices, max_edges, max_levels)` before `levels`. This export takes three unsigned 32-bit counts and returns nothing. Check for the export when loading older v1 modules. Limits persist across `setup` calls on the same instance. Each `run` starts with a fresh allowance.

Defaults are 2,000,000 output vertices across both layers (including closing points), 4,000,000 intermediate edges and 65,536 thresholds. Each candidate segment counts once before dropping exact contacts or reusing cuts in bands. A saddle contributes two segments. Every nonempty domain boundary edge in a band also counts, including an edge used in full. Zero permits none. Raised limits are capped internally to keep point IDs, output offsets and buffer lengths representable. The host must still ensure the mesh and scratch buffers fit in memory.

Allocation failure traps instead of returning an error code. Buffer growth can trap below the internal caps, especially with raised limits. Discard the instance after any trap and create a new one before retrying.

## Errors

Negative results indicate errors. Never use a descriptor from a failed call. A rejected `setup` leaves the previous mesh active. Coordinate, vertex index and cell checks occur in `run`, when the host has supplied the input buffers. Errors -1 through -4 therefore come from `run`.

| Code | Condition |
| --- | --- |
| -1 | Nonfinite coordinate |
| -2 | Vertex index out of range |
| -3 | Zero or nonfinite cell area, or ring area overflow or underflow |
| -4 | More than two cells share an edge, or neighbors overlap along it |
| -5 | Unclosed ring |
| -6 | Hole without an enclosing shell |
| -7 | Invalid levels or requested layers |
| -8 | Invalid dimensions or buffer length |
| -9 | Output vertex limit exceeded in `run` |
| -10 | Intermediate edge limit exceeded in `run` |
| -11 | Threshold limit exceeded in `levels` or `run` |
