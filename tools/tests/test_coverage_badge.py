"""Check the badge against small reports with unequal numbers of lines."""

from pathlib import Path
from xml.etree import ElementTree

import pytest

from tools.coverage_badge import generate

SHA = "a" * 40


@pytest.fixture
def reports(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    root = tmp_path / "reports"
    for component, source in (
        ("rust", "rust/src/lib.rs"),
        ("rust", "rust/src/mesh.rs"),
        ("ctypes", "python/native/src/lib.rs"),
        ("python", "python/src/bokeh_contour/__init__.py"),
        ("typescript", "typescript/src/index.ts"),
    ):
        path = Path(source)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.touch()
        folder = root / f"coverage-{component}-{SHA}"
        folder.mkdir(parents=True, exist_ok=True)
        with (folder / "lcov.info").open("a", encoding="utf-8") as f:
            f.write(f"SF:{source}\nDA:4,10\n")
            if component == "rust":
                f.write("DA:5,0\n")
            f.write("LH:1\nLF:3\nend_of_record\n")
    return root


def test_badge_counts_measured_lines_across_files(reports):
    output = Path("badge")
    generate(reports, output, SHA, 42)
    svg = ElementTree.parse(output / "coverage.svg").getroot()
    assert svg.attrib["aria-label"] == "Line coverage 71.43%"
    assert "71.43%" in tuple(svg.itertext())
    summary = (output / "README.md").read_text(encoding="utf-8")
    assert "| Rust kernel | 2 | 4 | 50.00% |" in summary
    assert "| **Combined** | **5** | **7** | **71.43%** |" in summary
    assert f"/commit/{SHA}" in summary and "/actions/runs/42" in summary


def test_missing_report_keeps_previous_badge(reports):
    output = Path("badge")
    generate(reports, output, SHA, 42)
    before = {p: p.read_bytes() for p in output.iterdir()}
    (reports / f"coverage-python-{SHA}").rename(reports / "coverage-python-old")
    with pytest.raises(FileNotFoundError):
        generate(reports, output, SHA, 43)
    assert all(path.read_bytes() == data for path, data in before.items())


@pytest.mark.parametrize(
    "record",
    (
        "",
        "SF:rust/src/lib.rs\nDA:4,1\nend_of_record\n",
        "SF:rust/src/mesh.rs\nDA:4,1\n",
        "SF:rust/src/mesh.rs\nDA:4,1\nDA:4,0\nend_of_record\n",
        "SF:rust/src/mesh.rs\nDA:4,-1\nend_of_record\n",
        "SF:rust/src/mesh.rs\nend_of_record\n",
    ),
)
def test_invalid_or_incomplete_records_stop_the_update(reports, record):
    report = reports / f"coverage-rust-{SHA}" / "lcov.info"
    report.write_text(
        "SF:rust/src/lib.rs\nDA:4,1\nend_of_record\n" + record, encoding="utf-8"
    )
    with pytest.raises(ValueError):
        generate(reports, Path("badge"), SHA, 42)
    assert not Path("badge").exists()
