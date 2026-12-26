// The kernel and the binding generator both expand this list.
errors! {
    /// A vertex coordinate is infinite or NaN.
    NonFiniteCoordinate = -1 => "coordinates must be finite",
    /// A face refers to a vertex outside the mesh.
    InvalidVertexIndex = -2 => "vertex index out of range",
    /// An active cell has zero or nonfinite area, or a ring area overflows or underflows.
    DegenerateCell = -3 => "zero or nonfinite cell area, or unrepresentable ring area",
    /// More than two cells share an edge or neighbors overlap along it.
    InvalidAdjacency = -4 => "more than two cells share an edge or neighbors overlap along it",
    /// A filled contour boundary failed to close.
    OpenRing = -5 => "unclosed ring",
    /// A hole has no enclosing exterior ring.
    OrphanHole = -6 => "hole without an enclosing shell",
    /// The thresholds are invalid for the requested layers.
    InvalidLevels = -7 => "invalid thresholds or layers",
    /// Dimensions or buffer lengths disagree or exceed the index range.
    InvalidShape = -8 => "invalid dimensions or buffer length",
    /// The result exceeds the configured vertex budget.
    VertexLimit = -9 => "output vertex limit exceeded",
    /// The extraction exceeds the intermediate edge budget.
    EdgeLimit = -10 => "intermediate edge limit exceeded",
    /// The request contains too many thresholds.
    LevelLimit = -11 => "threshold limit exceeded",
}
