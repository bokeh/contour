"""Exercise the release draft without GitHub access or live tags."""

import pytest

from tools import draft_notes as notes


def issue(kind, *labels):
    return {
        "issueType": {"name": kind} if kind else None,
        "labels": {"nodes": tuple({"name": name} for name in labels)},
    }


@pytest.mark.parametrize(
    ("issues", "section", "areas"),
    (
        ((issue("Bug"),), "Bug fixes", "Kernel"),
        ((issue("Feature", "area: python"),), "New features", "Python"),
        ((issue("Task", "REGRESSION"),), "Bug fixes", "Kernel"),
        ((issue("Task", "topic: memory"),), "Performance improvements", "Kernel"),
        (
            (issue("Feature", "topic: performance"),),
            "Performance improvements",
            "Kernel",
        ),
        ((issue("Bug", "topic: memory"),), "Bug fixes", "Kernel"),
        ((issue("Task", "topic: performance", "REGRESSION"),), "Bug fixes", "Kernel"),
        (
            (issue("Feature", "topic: memory", "BREAKING"),),
            "Breaking changes",
            "Kernel",
        ),
        ((issue(None, "topic: grids"),), "Other changes", "Kernel"),
        (
            (issue("Bug", "area: wasm"), issue("Feature", "area: rust", "BREAKING")),
            "Breaking changes",
            "Rust, WebAssembly",
        ),
    ),
)
def test_issue_classification(issues, section, areas):
    assert notes.classify(issues, ("rust/src/mesh.rs",)) == (section, areas)


def test_infrastructure_issue_labels():
    infra = issue("Task", "area: infrastructure")
    docs = issue("Task", "area: docs")
    assert notes.classify((infra,), ()) is None
    assert notes.classify((infra, docs), ()) == (
        "Other changes",
        "Documentation, Infrastructure",
    )


def test_draft_includes_direct_commits_and_skips_curated_changes(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    releases = tmp_path / "releases"
    releases.mkdir()

    def git(command, action, *args):
        assert command == "git"
        if action == "tag":
            return "v0.3.0-rc.1\nv0.2.0\nv0.1.0"
        if action == "log":
            assert args[-1] == "v0.2.0..HEAD"
            return "abc Merge branch\ndef Update the bundle"
        assert action == "diff-tree"
        return "rust/src/wasm.rs\nwasm/ABI.md"

    pr = {
        "title": "New mesh option",
        "number": 12,
        "closingIssuesReferences": {"nodes": (issue("Feature", "area: python"),)},
    }
    monkeypatch.setattr(notes, "run", git)
    monkeypatch.setattr(notes, "merged_pull", {"abc": pr, "def": None}.__getitem__)
    feature, other = notes.draft(offline=False)
    assert "**Python** — New mesh option" in feature
    assert f"[#12]({notes.REPO}/pull/12)" in feature
    assert "**WebAssembly, Documentation** — Update the bundle" in other
    assert f"[def]({notes.REPO}/commit/def)" in other
    (releases / "unreleased.md").write_text(feature, encoding="utf-8")
    assert tuple(notes.draft(offline=False)) == (other,)
    (releases / "0.3.0.md").write_text(other, encoding="utf-8")
    assert not tuple(notes.draft(offline=False))


def test_only_use_pr_merged_by_this_commit(monkeypatch):
    response = """{"data":{"repository":{"object":{"associatedPullRequests":{"nodes":[
        {"number": 1, "mergeCommit": null},
        {"number": 2, "mergeCommit": {"oid": "abc"}}
    ]}}}}}"""
    monkeypatch.setattr(notes, "run", lambda *args: response)
    assert notes.merged_pull("abc")["number"] == 2
    assert notes.merged_pull("def") is None


@pytest.mark.parametrize("include_infrastructure", (False, True))
def test_offline_before_first_release(tmp_path, monkeypatch, include_infrastructure):
    monkeypatch.chdir(tmp_path)
    paths = {
        "abc": ".github/workflows/ci.yml",
        "def": ".github/workflows/ci.yml\npython/tests/test_engine.py",
        "ghi": "site/guide.mjs",
    }

    def git(command, action, *args):
        assert command == "git"
        if action == "tag":
            return ""
        if action == "log":
            assert args[-1] == "HEAD"
            return "abc Update CI\ndef Test Python wheels\nghi First change"
        assert action == "diff-tree"
        return paths[args[-1]]

    monkeypatch.setattr(notes, "run", git)
    sections = notes.draft(offline=True, include_infrastructure=include_infrastructure)
    text = "\n".join(sections)
    assert ("**Infrastructure** — Update CI" in text) == include_infrastructure
    assert "**Documentation** — First change" in text
    assert "**Python, Infrastructure** — Test Python wheels" in text
