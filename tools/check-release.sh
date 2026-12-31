#!/bin/sh
# Use the same GitHub lookups during rehearsal and after approval.
set -eu
repo="repos/$GITHUB_REPOSITORY"
resolve_ref() {
    gh api "$repo/commits/$1" --jq .sha
}

commit=$(resolve_ref "$GITHUB_REF")
if [ "$commit" != "$GITHUB_SHA" ]; then
    echo "$GITHUB_REF no longer points to the tested commit" >&2
    exit 1
fi

# A branch rehearsal has no candidate tag yet. Exercise the real tag path too.
if [ "$GITHUB_REF_TYPE" = branch ]; then
    latest=$(gh api "$repo/releases/latest" --jq .tag_name)
    tagged=$(resolve_ref "refs/tags/$latest")
    test -n "$tagged"
    echo "Resolved $latest to $tagged"
fi

# GitHub allows any one listed reviewer to approve the deployment.
environment=$(gh api "$repo/environments/release")
if ! printf '%s\n' "$environment" | jq -e '
    [.protection_rules[] | select(.type == "required_reviewers")
      | .reviewers[].reviewer.slug] == ["release-manager"]
' >/dev/null; then
    echo "The release environment must require the release-manager team" >&2
    exit 1
fi
