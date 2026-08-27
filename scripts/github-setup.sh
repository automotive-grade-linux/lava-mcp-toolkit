#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors
#
# One-time setup: configures the two GitHub-native gates the workflows in
# .github/workflows/ rely on -- branch protection on `main` (PR + review +
# CI required before merge) and the `release` environment's required
# reviewers (human approval before a tagged release actually publishes
# anything). Neither of these can be expressed inside a workflow YAML file;
# they're repository settings, which is what this script applies via the
# GitHub API (through `gh api`) instead of clicking through the UI.
#
# Requires: `gh` CLI, authenticated (`gh auth login`) as someone with admin
# rights on the target repo.
#
# Usage:
#   REPO=youruser/lava-toolkit REVIEWERS=alice,bob ./scripts/github-setup.sh
#
# Safe to re-run -- both calls are idempotent (PUT, not POST).

set -euo pipefail

: "${REPO:?set REPO=owner/repo, e.g. REPO=youruser/lava-toolkit}"
: "${REVIEWERS:?set REVIEWERS=comma,separated,github,usernames who must approve releases}"

command -v gh >/dev/null 2>&1 || { echo "github-setup.sh: 'gh' CLI not found. https://cli.github.com/"; exit 1; }
gh auth status >/dev/null 2>&1 || { echo "github-setup.sh: run 'gh auth login' first."; exit 1; }

echo "==> Resolving reviewer user IDs for: $REVIEWERS"
reviewer_json="["
first=true
IFS=',' read -ra NAMES <<< "$REVIEWERS"
for name in "${NAMES[@]}"; do
  id="$(gh api "users/$name" --jq .id)"
  [ "$first" = true ] && first=false || reviewer_json+=","
  reviewer_json+="{\"type\":\"User\",\"id\":$id}"
  echo "    $name -> id $id"
done
reviewer_json+="]"

echo "==> Creating/updating the 'release' environment with required reviewers"
# NOTE: environment protection rules (required reviewers) are available on
# GitHub Free for *public* repositories; private repos need GitHub Team or
# Enterprise. Check GitHub's current plan comparison if this call fails
# with a plan-related error on a private repo.
gh api \
  --method PUT \
  "repos/$REPO/environments/release" \
  --input - <<EOF
{
  "reviewers": $reviewer_json,
  "deployment_branch_policy": null
}
EOF

echo "==> Setting branch protection on 'main'"
gh api \
  --method PUT \
  "repos/$REPO/branches/main/protection" \
  --input - <<EOF
{
  "required_status_checks": {
    "strict": true,
    "contexts": ["ci-summary"]
  },
  "enforce_admins": true,
  "required_pull_request_reviews": {
    "required_approving_review_count": 1,
    "require_code_owner_reviews": true,
    "dismiss_stale_reviews": true
  },
  "restrictions": null,
  "allow_force_pushes": false,
  "allow_deletions": false
}
EOF

echo ""
echo "Done. Verify at:"
echo "  https://github.com/$REPO/settings/branches"
echo "  https://github.com/$REPO/settings/environments"
echo ""
echo "Remember to also edit .github/CODEOWNERS -- it still has a placeholder."
