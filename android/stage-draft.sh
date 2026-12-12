#!/usr/bin/env bash
# Never create or publish a release. Verify the exact draft before each upload.
set -euo pipefail
repo="repos/$GITHUB_REPOSITORY"
for file in "$@"; do
    name=$(basename "$file")
    [[ $name =~ ^[a-zA-Z0-9.-]+$ ]]
    data=$(gh api "$repo/releases/$DRAFT")
    jq -e --arg tag "$TAG" '.draft and .prerelease and .tag_name==$tag' <<<"$data"
    id=$(jq -r --arg n "$name" '.assets[]|select(.name==$n)|.id' <<<"$data")
    if [[ -z $id ]]; then
        id=$(curl -fsS -X POST -H "Authorization: Bearer $GH_TOKEN" -H 'Content-Type: application/octet-stream' \
            --data-binary "@$file" "https://uploads.github.com/$repo/releases/$DRAFT/assets?name=$name" | jq -er .id)
    fi
    temp=$(mktemp)
    gh api -H 'Accept: application/octet-stream' "$repo/releases/assets/$id" > "$temp"
    cmp "$file" "$temp"
    sha256sum "$temp"
    unlink "$temp"
done
