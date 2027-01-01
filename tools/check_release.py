"""Verify the GitHub release ref and approval gate before and after approval."""

import json
import os
import subprocess


def api(endpoint):
    repo = os.environ["GITHUB_REPOSITORY"]
    return json.loads(
        subprocess.check_output(("gh", "api", f"repos/{repo}/{endpoint}"))
    )


def check():
    ref = os.environ["GITHUB_REF"]
    commit = api(f"commits/{ref}")["sha"]
    if not commit or commit != os.environ["GITHUB_SHA"]:
        raise ValueError(f"{ref} no longer points to the tested commit")

    # Also exercise the full tag ref during a branch rehearsal.
    if os.environ["GITHUB_REF_TYPE"] == "branch":
        latest = api("releases/latest")["tag_name"]
        tagged = api(f"commits/refs/tags/{latest}")["sha"]
        if not tagged:
            raise ValueError(f"Cannot resolve {latest}")
        print(f"Resolved {latest} to {tagged}")

    # GitHub allows any one listed reviewer to approve the deployment.
    rules = api("environments/release")["protection_rules"]
    reviewers = [
        entry["reviewer"].get("slug")
        for rule in rules
        if rule["type"] == "required_reviewers"
        for entry in rule["reviewers"]
    ]
    if reviewers != ["release-manager"]:
        raise ValueError(
            "The release environment must require the release-manager team"
        )


if __name__ == "__main__":
    check()
