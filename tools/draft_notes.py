"""Draft Markdown for changes since the previous stable tag, without editing curated notes."""

import argparse
import json
import re
import subprocess
from collections import defaultdict
from pathlib import Path

REPO = "https://github.com/bokeh/contour"
QUERY = """
query($sha: GitObjectID!) {
  repository(owner: "bokeh", name: "contour") {
    object(oid: $sha) {
      ... on Commit {
        associatedPullRequests(first: 10) {
          nodes {
            number title mergeCommit { oid }
            closingIssuesReferences(first: 50) {
              nodes { issueType { name } labels(first: 50) { nodes { name } } }
            }
          }
        }
      }
    }
  }
}
"""
AREAS = {
    "kernel": "Kernel",
    "rust": "Rust",
    "typescript": "TypeScript",
    "python": "Python",
    "wasm": "WebAssembly",
    "docs": "Documentation",
    "demos": "Demos",
    "infrastructure": "Infrastructure",
}
SECTIONS = (
    "Breaking changes",
    "New features",
    "Performance improvements",
    "Bug fixes",
    "Other changes",
)


def run(*args):
    return subprocess.check_output(args, encoding="utf-8").strip()


def merged_pull(sha):
    data = json.loads(
        run("gh", "api", "graphql", "-F", f"sha={sha}", "-f", f"query={QUERY}")
    )
    commit = data["data"]["repository"]["object"]
    if commit:
        for pr in commit["associatedPullRequests"]["nodes"]:
            if pr["mergeCommit"] and pr["mergeCommit"]["oid"] == sha:
                return pr
    return None


def area(path):
    if path.startswith("rust/src/wasm"):
        return "wasm"
    if path.startswith("rust/src/"):
        return "kernel"
    root = path.split("/")[0]
    if root in ("site", "releases") or path.endswith(".md"):
        return "docs"
    return root if root in AREAS else "infrastructure"


def classify(issues, paths, *, include_infrastructure=False):
    labels = {label["name"] for issue in issues for label in issue["labels"]["nodes"]}
    types = {i["issueType"]["name"] for i in issues if i["issueType"]}
    areas = {key for key in AREAS if f"area: {key}" in labels} or {
        area(path) for path in paths
    }
    if areas == {"infrastructure"} and not include_infrastructure:
        return None
    if "BREAKING" in labels:
        section = "Breaking changes"
    elif "REGRESSION" in labels or "Bug" in types:
        section = "Bug fixes"
    elif labels & {"topic: performance", "topic: memory"}:
        section = "Performance improvements"
    elif "Feature" in types:
        section = "New features"
    else:
        section = "Other changes"
    return section, ", ".join(title for key, title in AREAS.items() if key in areas)


def draft(offline, *, include_infrastructure=False):
    tags = run("git", "tag", "--merged", "HEAD", "--sort=-version:refname").splitlines()
    base = next((tag for tag in tags if re.fullmatch(r"v\d+\.\d+\.\d+", tag)), None)
    commits = run(
        "git",
        "log",
        "--first-parent",
        "--format=%H %s",
        f"{base}..HEAD" if base else "HEAD",
    )
    curated = "\n".join(
        path.read_text(encoding="utf-8") for path in Path("releases").glob("*.md")
    )
    groups = defaultdict(list)
    for commit in commits.splitlines():
        sha, _, title = commit.partition(" ")
        ref, url = sha[:8], f"{REPO}/commit/{sha}"
        if f"({url})" in curated:
            continue
        pr = None if offline else merged_pull(sha)
        issues = ()
        if pr:
            ref, url = f"#{pr['number']}", f"{REPO}/pull/{pr['number']}"
            if f"({url})" in curated:
                continue
            title = pr["title"]
            issues = pr["closingIssuesReferences"]["nodes"]
        paths = run(
            "git",
            "diff-tree",
            "--root",
            "--diff-merges=first-parent",
            "--no-commit-id",
            "--name-only",
            "-r",
            sha,
        )
        entry = classify(
            issues, paths.splitlines(), include_infrastructure=include_infrastructure
        )
        if entry is None:
            continue
        section, components = entry
        prefix = f"**{components}** — " if components else ""
        groups[section].append(f"- {prefix}{title} ([{ref}]({url}))")
    for section in SECTIONS:
        if groups[section]:
            yield f"## {section}\n\n" + "\n".join(sorted(groups[section]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--offline", action="store_true", help="Use local commits and paths only"
    )
    parser.add_argument(
        "--include-infrastructure",
        action="store_true",
        help="Include infrastructure-only changes",
    )
    args = parser.parse_args()
    sections = draft(args.offline, include_infrastructure=args.include_infrastructure)
    print("\n\n".join(sections))
