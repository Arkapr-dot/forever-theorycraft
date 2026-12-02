#!/usr/bin/env bash
# Called by the owner-only staging workflow on main. The owner publishes the draft.
set -euo pipefail

fail() { echo "$*" >&2; exit 1; }
part='(0|[1-9][0-9]*)'
[[ $RELEASE_TAG =~ ^v$part\.$part\.$part$ ]] || fail 'Expected a stable version tag such as v0.2.0.'
[[ $CANDIDATE_ID =~ ^[1-9][0-9]*$ ]] || fail 'Expected a numeric artifact ID.'
api="repos/$GITHUB_REPOSITORY"
tag="$RELEASE_TAG"
installer="Forever-Theorycraft-$tag-windows-x64-setup.exe"
title="Forever Theorycraft $tag"

work=$(mktemp -d)
cd "$work"
gh api "$api/actions/artifacts/$CANDIDATE_ID" > artifact.json
run=$(jq -er '.workflow_run.id' artifact.json)
gh api "$api/actions/runs/$run" > run.json
jq -e --arg repo "$GITHUB_REPOSITORY" '
  .path == ".github/workflows/character-builder.yml" and .event == "workflow_dispatch"
  and .head_branch == "main" and .head_repository.full_name == $repo
  and .status == "completed" and .conclusion == "success"
' run.json >/dev/null || fail 'A successful manual Desktop Character Builder run on main is required.'
sha=$(jq -er '.head_sha' run.json)
attempt=$(jq -er '.run_attempt' run.json)
jq -e --arg sha "$sha" --arg name "Qualified-desktop-$tag-attempt-$attempt" '
  .expired == false and .name == $name and .workflow_run.head_sha == $sha
' artifact.json >/dev/null || fail 'The selected artifact does not qualify for this version and run attempt.'
gh api "$api/compare/$sha...main" --jq .status | grep -Eq '^(identical|ahead)$' || fail 'Candidate is outside main history.'
gh api "$api/actions/runs/$run/jobs?filter=latest&per_page=100" > jobs.json
for job in 'Headless Rust checks' 'Build Windows x64 installer' 'Verify installed Windows application'; do
  jq -e --arg job "$job" 'any(.jobs[]; .name == $job and .conclusion == "success")' jobs.json >/dev/null ||
    fail "Required qualification job did not pass: $job"
done

gh api "$api/actions/artifacts/$CANDIDATE_ID/zip" > candidate.zip
archive_digest=$(sha256sum candidate.zip | cut -d' ' -f1)
jq -e --arg digest "sha256:$archive_digest" '.digest == $digest' artifact.json >/dev/null || fail 'Artifact digest mismatch.'
for asset in "$installer" SHA256SUMS.txt RELEASE_NOTES.md; do
  unzip -p candidate.zip "$asset" > "$asset"
  [[ -s "$asset" ]] || fail "Missing candidate file: $asset"
done
sha256sum "$installer" > verified.txt
cmp verified.txt SHA256SUMS.txt || fail 'Installer checksum or filename mismatch.'
grep -Fq "Source commit $sha " RELEASE_NOTES.md || fail 'Release notes have the wrong source revision.'
printf '\nQualified artifact %s.\n' "$CANDIDATE_ID" >> RELEASE_NOTES.md

# A retry can reuse a matching lightweight tag or finish its own incomplete draft.
gh api "$api/git/matching-refs/tags/$tag" > refs.json
target=$(jq -r --arg ref "refs/tags/$tag" '.[] | select(.ref == $ref) | .object.sha' refs.json)
[[ -z $target || $target == "$sha" ]] || fail 'The existing tag points elsewhere.'
gh api --paginate "$api/releases?per_page=100" | jq -s --arg tag "$tag" '
  [.[][] | select(.tag_name == $tag)] | if length > 1 then error("ambiguous release") else .[0] end
' > release.json
if jq -e '. != null' release.json >/dev/null; then
  jq -e --arg title "$title" --rawfile notes RELEASE_NOTES.md '
    .draft and .name == $title and ((.body | rtrimstr("\n")) == ($notes | rtrimstr("\n")))
  ' release.json >/dev/null || fail 'An existing release or a different draft already owns this tag.'
fi
if [[ -z $target ]]; then
  gh api --method POST "$api/git/refs" -f ref="refs/tags/$tag" -f sha="$sha" >/dev/null
fi
if jq -e '. == null' release.json >/dev/null; then
  gh release create "$tag" --repo "$GITHUB_REPOSITORY" --verify-tag --draft --target "$sha" \
    --title "$title" --notes-file RELEASE_NOTES.md
fi
for asset in "$installer" SHA256SUMS.txt; do
  if ! jq -e --arg name "$asset" 'any(.assets[]?; .name == $name)' release.json >/dev/null; then
    gh release upload "$tag" --repo "$GITHUB_REPOSITORY" "$asset"
  fi
done
# Verify both server-side asset digests before pointing the owner to the draft.
release_url=$(gh release view "$tag" --repo "$GITHUB_REPOSITORY" --json apiUrl --jq .apiUrl)
gh api "$release_url" > staged.json
jq -e --arg tag "$tag" --arg title "$title" '.draft and .tag_name == $tag and .name == $title and (.assets | length == 2)' \
  staged.json >/dev/null || fail 'Expected the matching draft with exactly two assets.'
[[ $(gh api "$api/git/ref/tags/$tag" --jq .object.sha) == "$sha" ]] || fail 'Tag no longer identifies the qualified commit.'
for asset in "$installer" SHA256SUMS.txt; do
  digest=$(sha256sum "$asset" | cut -d' ' -f1)
  jq -e --arg name "$asset" --arg digest "sha256:$digest" \
    'any(.assets[]; .name == $name and .state == "uploaded" and .digest == $digest)' staged.json >/dev/null ||
    fail "Staged asset failed verification: $asset"
done
jq -r '"Verified draft: " + .html_url' staged.json >> "$GITHUB_STEP_SUMMARY"
