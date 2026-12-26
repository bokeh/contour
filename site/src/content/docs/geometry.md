---
title: Reading the geometry
description: Work with packed coordinate arrays, paths, exterior rings and holes.
---

The [output](../api/contour/struct.Output.html) stores coordinates in two buffers, `lines` and `fills`. Offsets group these points into paths, rings and polygons without allocating one object per shape.

In Rust, each point is an `[f64; 2]`. In [TypeScript](../typescript-api/#output) and raw WebAssembly, coordinates are interleaved x, y values in a `Float64Array`. Multiply point offsets by two when slicing those flat coordinate arrays. In [Python](../python-api/#output) the offsets index rows of an `(n, 2)` NumPy array directly.

## Lines

For each threshold, `levels` gives a range of paths. Each pair of consecutive entries in `paths` gives a range of coordinate pairs in `lines`. Higher values lie on the left of an ordinary directed line. At exact-level contacts or plateaus, merged paths can contain segments in either direction. Do not use line direction to classify those contacts.

| Buffer | Example | Meaning |
| --- | --- | --- |
| `levels` | `[0, 2, 2]` | Two paths at the first level, none at the second |
| `paths` | `[0, 3, 5]` | One path with three points, another with two |
| `lines` | Five coordinate pairs | Points in drawing order |

Ranges include the start and exclude the end. Equal adjacent offsets preserve empty results, so the level indices still match your input.

## Filled bands

Between two consecutive thresholds, the lower bound is exclusive and the upper bound is inclusive. For levels 20, 30 and 40, a sample of exactly 30 belongs to the first band. Use infinite outer limits to include values beyond your finite thresholds.

Follow the buffers from outside to inside.

1. `bands` selects polygons for a level interval.
2. `polygons` selects the rings of one polygon.
3. `rings` selects coordinate pairs from `fills`.

The first ring is the counterclockwise exterior. The remaining rings are clockwise holes. Every ring repeats its first point. Draw all rings of a polygon together to preserve its holes.

[Walk a band in Rust](../api/contour/#layers-and-offsets)
