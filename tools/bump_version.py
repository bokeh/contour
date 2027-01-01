"""Prepare the next stable version and notes locally. Run from the repository root."""

import argparse
import re
from pathlib import Path

from .distributions import check_notes, release_version, require, version_parts


def bump(version, summary=None):
    current = release_version()
    require(version_parts(version) > version_parts(current), "Version must increase")
    edits = {}

    # Check every expected match before writing. Avoid reformatting manifests
    # or changing unrelated dependencies that happen to have the same version.
    def update(file, prefix, old=current, new=version, count=1):
        path = Path(file)
        text = path.read_text(encoding="utf-8")
        pattern = rf'^({prefix})"{re.escape(old)}"'
        changed, matches = re.subn(pattern, rf'\g<1>"{new}"', text, flags=re.MULTILINE)
        require(
            matches == count, f"Expected {count} version entries for {old} in {file}"
        )
        if changed != text:
            edits[path] = changed

    for file in (
        "rust/Cargo.toml",
        "python/native/Cargo.toml",
        "python/pyproject.toml",
    ):
        update(file, "version = ")
    update(
        "Cargo.lock", r'name = "(?:bokeh-contour|contour-ctypes)"\nversion = ', count=2
    )
    update("typescript/package.json", '  "version": ')
    update(
        "typescript/package-lock.json",
        r' *"name": "@bokeh/contour",\n *"version": ',
        count=2,
    )
    update(
        "README.md",
        "bokeh-contour = ",
        current.rsplit(".", 1)[0],
        version.rsplit(".", 1)[0],
    )

    notes = Path("releases") / f"{version}.md"
    if notes.exists():
        require(summary is None, f"Omit --summary to keep the existing {notes}")
        check_notes(version, publishing=False)
    else:
        summary = (summary or "").strip()
        require(
            summary and not summary.startswith("#") and "\n" not in summary,
            "Supply a one-line --summary or prepare the versioned notes first",
        )
        edits[notes] = f"# Bokeh Contour {version}\n\nUnreleased\n\n{summary}\n"

    for path, text in edits.items():
        path.write_text(text, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version", help="New MAJOR.MINOR.PATCH without the v prefix")
    parser.add_argument("--summary", help="Opening paragraph for a new release note")
    args = parser.parse_args()
    try:
        bump(args.version, args.summary)
    except ValueError as error:
        parser.error(str(error))
    print(
        f"Prepared {args.version}. Review the diff and date releases/{args.version}.md before tagging."
    )
