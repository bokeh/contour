"""Run the version helper against copies of the real manifests and lockfiles."""

import json
import shutil
import tomllib
from pathlib import Path

import pytest

from tools.bump_version import bump
from tools.distributions import release_version, version_parts


@pytest.fixture
def current(tmp_path, monkeypatch):
    monkeypatch.delenv("GITHUB_REF_TYPE", raising=False)
    version = release_version()
    for file in (
        "rust/Cargo.toml",
        "python/native/Cargo.toml",
        "python/pyproject.toml",
        "typescript/package.json",
        "typescript/package-lock.json",
        "Cargo.lock",
        "README.md",
        f"releases/{version}.md",
    ):
        (tmp_path / file).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(file, tmp_path / file)
    monkeypatch.chdir(tmp_path)
    return version


def test_bump_keeps_unrelated_dependencies_and_notes(current):
    major, minor, _ = version_parts(current)
    version = f"{major}.{minor + 1}.0"
    lock = Path("Cargo.lock")
    before = tomllib.loads(lock.read_text(encoding="utf-8"))["package"]
    notes = Path(f"releases/{current}.md").read_bytes()
    bump(version, "New contour features.")
    assert release_version() == version
    assert (
        json.loads(Path("typescript/package.json").read_bytes())["version"] == version
    )
    assert (
        tomllib.loads(Path("python/pyproject.toml").read_text(encoding="utf-8"))[
            "project"
        ]["version"]
        == version
    )
    assert (
        tomllib.loads(Path("python/native/Cargo.toml").read_text(encoding="utf-8"))[
            "package"
        ]["version"]
        == version
    )
    for package in before:
        if package["name"] in ("bokeh-contour", "contour-ctypes"):
            package["version"] = version
    assert tomllib.loads(lock.read_text(encoding="utf-8"))["package"] == before
    assert f'bokeh-contour = "{major}.{minor + 1}"' in Path("README.md").read_text(
        encoding="utf-8"
    )
    assert Path(f"releases/{current}.md").read_bytes() == notes
    assert (
        Path(f"releases/{version}.md")
        .read_text(encoding="utf-8")
        .endswith("Unreleased\n\nNew contour features.\n")
    )


def test_patch_preserves_curated_notes(current):
    major, minor, patch = version_parts(current)
    version = f"{major}.{minor}.{patch + 1}"
    notes = Path(f"releases/{version}.md")
    body = f"# Bokeh Contour {version}\n\nUnreleased\n\nNew features — Δ.\n"
    notes.write_text(body, encoding="utf-8")
    with pytest.raises(ValueError, match="existing"):
        bump(version, "Replacement")
    assert release_version() == current
    bump(version)
    assert notes.read_text(encoding="utf-8") == body
    assert release_version() == version


def test_reject_invalid_inputs_before_writing(current):
    for version in (current, "0.0.0", "2.0", "v2.0.0", "02.0.0", "2.0.0-rc.1"):
        with pytest.raises(ValueError):
            bump(version, "New features.")
    Path("python/pyproject.toml").write_text('version = "1.2"\n', encoding="utf-8")
    with pytest.raises(ValueError, match=r"pyproject\.toml"):
        bump("999.0.0", "New features.")
    assert release_version() == current
