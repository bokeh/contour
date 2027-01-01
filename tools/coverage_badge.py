"""Build the coverage branch from the four LCOV artifacts of one CI run."""

import os
import sys
from pathlib import Path

from .lcov import line_counts

COMPONENTS = (
    ("rust", "Rust kernel", "rust/src/*.rs"),
    ("ctypes", "Rust ctypes adapter", "python/native/src/lib.rs"),
    ("python", "Python API", "python/src/bokeh_contour/*.py"),
    ("typescript", "TypeScript API", "typescript/src/index.ts"),
)


def badge(percent):
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="125" height="20"
    role="img" aria-label="Line coverage {percent}">
  <title>Line coverage {percent}</title>
  <clipPath id="round"><rect width="125" height="20" rx="3"/></clipPath>
  <g clip-path="url(#round)">
    <rect width="66" height="20" fill="#555"/>
    <rect x="66" width="59" height="20" fill="#146b87"/>
  </g>
  <g fill="white" text-anchor="middle" font-family="Verdana,DejaVu Sans,sans-serif" font-size="11">
    <text x="33" y="14">coverage</text>
    <text x="95.5" y="14">{percent}</text>
  </g>
</svg>
"""


def generate(reports, output, sha, run_id):
    repo = "https://github.com/bokeh/contour"
    rows = [
        "# Line coverage",
        "",
        f"[CI run]({repo}/actions/runs/{run_id}) for [`{sha[:7]}`]({repo}/commit/{sha}) on `main`.",
        "",
        "| Component | Covered | Measured | Coverage |",
        "| --- | ---: | ---: | ---: |",
    ]
    covered = total = 0
    for name, label, pattern in COMPONENTS:
        report = reports / f"coverage-{name}-{sha}" / "lcov.info"
        files = line_counts(
            report.read_text(encoding="utf-8"), set(Path().glob(pattern))
        )
        # LLVM and Node summary counts can include lines without a DA record.
        hits = sum(n > 0 for counts in files.values() for n in counts.values())
        lines = sum(map(len, files.values()))
        rows.append(f"| {label} | {hits:,} | {lines:,} | {hits / lines:.2%} |")
        covered += hits
        total += lines

    percent = f"{covered / total:.2%}"
    rows.extend(
        (
            f"| **Combined** | **{covered:,}** | **{total:,}** | **{percent}** |",
            "",
            "Each measured source line counts once. The CI run includes the individual reports for 14 days.",
            "",
        )
    )
    output.mkdir(parents=True, exist_ok=True)
    (output / "README.md").write_text("\n".join(rows), encoding="utf-8")
    (output / "coverage.svg").write_text(badge(percent), encoding="utf-8")


if __name__ == "__main__":
    generate(
        Path(sys.argv[1]),
        Path(sys.argv[2]),
        os.environ["GITHUB_SHA"],
        os.environ["CI_RUN_ID"],
    )
