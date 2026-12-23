#!/usr/bin/env bash
# The last steps before LarOS goes public, run by the owner on his own machine
# (they change repository settings, which only the owner can do). Read
# docs/going-public.md first. Each step prints what it does; safe to run again.
#
#   scripts/go-public.sh            ask before each step
#   scripts/go-public.sh --yes      no questions
set -euo pipefail

OWNER=lucasromanomr
OLD=lar
NEW=lar.os
YES=${1:-}

say() { printf '\n== %s\n' "$*"; }
ask() { [[ $YES == --yes ]] && return 0; read -r -p "$1 [y/N] " a; [[ $a == y || $a == Y ]]; }
command -v gh >/dev/null || { echo "install the GitHub CLI: brew install gh && gh auth login" >&2; exit 1; }

REPO=$OWNER/$NEW
if gh api "repos/$OWNER/$NEW" >/dev/null 2>&1; then
  say "already renamed to $REPO"
elif ask "1. Rename $OWNER/$OLD to $REPO?"; then
  gh api -X PATCH "repos/$OWNER/$OLD" -f name="$NEW" --jq '"renamed to " + .full_name'
  # GitHub keeps redirecting the old name; local clones should still point at the new one.
  git remote set-url origin "https://github.com/$REPO.git" 2>/dev/null || true
fi

say "2. Repository settings: squash merge only, delete merged branches, issues on, wiki off"
ask "Apply them?" && gh api -X PATCH "repos/$REPO" \
  -F allow_squash_merge=true -F allow_merge_commit=false -F allow_rebase_merge=false \
  -f squash_merge_commit_title=PR_TITLE -f squash_merge_commit_message=PR_BODY \
  -F delete_branch_on_merge=true -F has_issues=true -F has_wiki=false -F has_projects=false \
  -f description="LarOS: a home server in Rust for Raspberry Pi and PCs, with a macOS/iOS-style web interface" \
  -f homepage="https://larosapp.lucasromano.me/" --jq '"settings applied to " + .full_name'

say "3. Actions: allowed, read-only token by default, cannot approve pull requests"
ask "Apply them?" && {
  gh api -X PUT "repos/$REPO/actions/permissions" -F enabled=true -f allowed_actions=all
  gh api -X PUT "repos/$REPO/actions/permissions/workflow" -f default_workflow_permissions=read \
    -F can_approve_pull_request_reviews=false
  echo "Actions on"
}

say "4. Make the repository PUBLIC (Actions minutes become free; the CI workflows start running)"
if [[ $(gh api "repos/$REPO" --jq .private) == false ]]; then
  echo "already public"
elif ask "Make $REPO public now? This cannot be undone quietly: forks and clones can exist right away."; then
  gh api -X PATCH "repos/$REPO" -f visibility=public --jq '"visibility: " + .visibility'
fi

say "5. Private vulnerability reporting (SECURITY.md) and Dependabot alerts"
ask "Turn them on?" && {
  gh api -X PUT "repos/$REPO/private-vulnerability-reporting" >/dev/null && echo "vulnerability reporting on"
  gh api -X PUT "repos/$REPO/vulnerability-alerts" >/dev/null && echo "Dependabot alerts on"
}

say "5b. GitHub Pages for the project page (site/, published by .github/workflows/pages.yml)"
ask "Turn Pages on?" && {
  gh api -X POST "repos/$REPO/pages" -f build_type=workflow >/dev/null 2>&1 ||
    gh api -X PUT "repos/$REPO/pages" -f build_type=workflow >/dev/null
  gh workflow run pages.yml --repo "$REPO" && echo "Pages on: https://larosapp.lucasromano.me/ (first publish takes a minute)"
}

say "6. Protect main: PR required, your approval as code owner, checks server + web, no force-push"
# Branch protection on a free private repository is not available, so this runs after step 4.
# On a personal repository only you (the sole collaborator) can merge at all. enforce_admins
# stays false so you can still merge your own PRs: GitHub never lets an author approve their
# own PR, so for those you tick "Merge without waiting for requirements to be met" after the
# checks pass.
ask "Protect main?" && gh api -X PUT "repos/$REPO/branches/main/protection" --input - <<'JSON' --jq '"main protected"'
{
  "required_status_checks": { "strict": true, "checks": [ { "context": "server" }, { "context": "web" } ] },
  "enforce_admins": false,
  "required_pull_request_reviews": {
    "required_approving_review_count": 1,
    "require_code_owner_reviews": true,
    "dismiss_stale_reviews": true,
    "require_last_push_approval": true
  },
  "restrictions": null,
  "required_linear_history": true,
  "allow_force_pushes": false,
  "allow_deletions": false,
  "required_conversation_resolution": true
}
JSON

say "7. Copilot code review stays OFF"
echo "Check https://github.com/$REPO/settings/rules has no Copilot review ruleset, and"
echo "https://github.com/settings/copilot has automatic code review turned off."
echo
echo "Done. Next: publish the first release (docs/releasing.md) and try the install command (docs/install.md)."
