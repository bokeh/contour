"""Check the approval gate against recorded shapes of GitHub CLI responses."""

import json

import pytest

from tools import check_release


@pytest.fixture
def gate(monkeypatch):
    monkeypatch.setenv("GITHUB_REPOSITORY", "bokeh/contour")
    monkeypatch.setenv("GITHUB_SHA", "candidate")
    responses = {
        "commits/refs/heads/main": {"sha": "candidate"},
        "releases/latest": {"tag_name": "v0.1.0"},
        "commits/refs/tags/v0.1.0": {"sha": "published"},
        "commits/refs/tags/v0.1.1": {"sha": "candidate"},
        "environments/release": {
            "protection_rules": [
                {
                    "type": "required_reviewers",
                    "reviewers": [{"reviewer": {"slug": "release-manager"}}],
                }
            ]
        },
    }

    def gh(args):
        cmd, method, endpoint = args
        assert (cmd, method) == ("gh", "api")
        assert endpoint.startswith("repos/bokeh/contour/")
        return json.dumps(
            responses[endpoint.removeprefix("repos/bokeh/contour/")]
        ).encode()

    monkeypatch.setattr(check_release.subprocess, "check_output", gh)
    return responses


def test_rehearsal_checks_published_tag(gate, monkeypatch, capsys):
    monkeypatch.setenv("GITHUB_REF_TYPE", "branch")
    monkeypatch.setenv("GITHUB_REF", "refs/heads/main")
    check_release.check()
    assert "Resolved v0.1.0 to published" in capsys.readouterr().out
    gate["commits/refs/tags/v0.1.0"]["sha"] = ""
    with pytest.raises(ValueError, match="Cannot resolve"):
        check_release.check()


@pytest.mark.parametrize(
    "kind,ref", (("branch", "refs/heads/main"), ("tag", "refs/tags/v0.1.1"))
)
def test_ref_and_reviewer_must_match(gate, monkeypatch, kind, ref):
    monkeypatch.setenv("GITHUB_REF_TYPE", kind)
    monkeypatch.setenv("GITHUB_REF", ref)
    if kind == "tag":
        del gate["releases/latest"]
    check_release.check()
    gate[f"commits/{ref}"]["sha"] = "old"
    with pytest.raises(ValueError, match="tested commit"):
        check_release.check()
    gate[f"commits/{ref}"]["sha"] = "candidate"
    (rule,) = gate["environments/release"]["protection_rules"]
    for reviewers in (
        [],
        [{"reviewer": {"slug": "other"}}],
        [*rule["reviewers"], {"reviewer": {}}],
    ):
        rule["reviewers"] = reviewers
        with pytest.raises(ValueError, match="release-manager"):
            check_release.check()
