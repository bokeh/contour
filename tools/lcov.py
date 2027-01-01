"""Read per-line execution counts from the CI coverage reports."""

import os
from pathlib import Path


def line_counts(lcov, expected):
    files = {}
    current = None
    for row in lcov.splitlines():
        if row.startswith("SF:"):
            path = Path(row[3:])
            if current is not None or path in files:
                raise ValueError(f"Duplicate or unfinished LCOV record at {path}")
            current = files[path] = {}
        elif row.startswith("DA:"):
            line, hits, *_ = row[3:].split(",")
            line, hits = int(line), int(hits)
            if current is None or line < 1 or hits < 0 or line in current:
                raise ValueError(f"Invalid LCOV line record {row}")
            current[line] = hits
        elif row == "end_of_record":
            if not current:
                raise ValueError("Empty LCOV record")
            current = None
    if current is not None or not files or files.keys() != expected:
        raise ValueError(
            f"Expected complete LCOV records for {expected}, got {set(files)}"
        )
    return files


def write_summary(directory, summary):
    (directory / "summary.md").write_text(summary, encoding="utf-8")
    print(summary)
    if path := os.getenv("GITHUB_STEP_SUMMARY"):
        with Path(path).open("a", encoding="utf-8") as output:
            output.write(summary)
