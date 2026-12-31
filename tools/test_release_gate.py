"""Exercise the release gate with a local stand-in for the GitHub CLI."""

import os
import subprocess

import pytest


@pytest.fixture
def gate(tmp_path, monkeypatch):
    gh = tmp_path / "gh"
    gh.write_text(
        """#!/bin/sh
set -eu
test "$1" = api
case "$2" in
  repos/bokeh/contour/commits/refs/heads/main) echo candidate ;;
  repos/bokeh/contour/releases/latest) echo v0.1.0 ;;
  repos/bokeh/contour/commits/refs/tags/v0.1.0) echo "$LATEST" ;;
  repos/bokeh/contour/commits/refs/tags/v0.1.1) echo candidate ;;
  repos/bokeh/contour/environments/release)
    printf '{"protection_rules":[{"type":"required_reviewers","reviewers":%s}]}' "$REVIEWERS" ;;
  *) exit 1 ;;
esac
"""
    )
    gh.chmod(0o700)
    monkeypatch.setenv("PATH", os.pathsep.join((str(tmp_path), os.environ["PATH"])))
    monkeypatch.setenv("GITHUB_REPOSITORY", "bokeh/contour")
    monkeypatch.setenv("LATEST", "published")
    monkeypatch.setenv("GITHUB_SHA", "candidate")
    monkeypatch.setenv("REVIEWERS", '[{"reviewer":{"slug":"release-manager"}}]')

    def check(kind):
        ref = "refs/heads/main" if kind == "branch" else "refs/tags/v0.1.1"
        monkeypatch.setenv("GITHUB_REF_TYPE", kind)
        monkeypatch.setenv("GITHUB_REF", ref)
        return subprocess.run(
            ("sh", "tools/check-release.sh"),
            check=False,
            capture_output=True,
            text=True,
        )

    return check


def test_rehearsal_checks_published_tag(gate, monkeypatch):
    result = gate("branch")
    assert result.returncode == 0 and "v0.1.0" in result.stdout
    monkeypatch.setenv("LATEST", "")
    assert gate("branch").returncode != 0


@pytest.mark.parametrize("kind", ("branch", "tag"))
def test_ref_and_reviewer_must_match(gate, kind, monkeypatch):
    assert gate(kind).returncode == 0
    monkeypatch.setenv("GITHUB_SHA", "old")
    assert gate(kind).returncode != 0
    monkeypatch.setenv("GITHUB_SHA", "candidate")
    for reviewers in (
        "[]",
        '[{"reviewer":{"slug":"other"}}]',
        '[{"reviewer":{"slug":"release-manager"}},{"reviewer":{}}]',
    ):
        monkeypatch.setenv("REVIEWERS", reviewers)
        assert gate(kind).returncode != 0
