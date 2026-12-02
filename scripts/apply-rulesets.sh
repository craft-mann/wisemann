#!/usr/bin/env bash
# Create or update the repository rulesets in .github/rulesets/*.json with the GitHub CLI.
# Needs admin rights on the repository, and a public repository (or a paid plan): GitHub refuses
# rulesets on free private repositories. Safe to run again: a ruleset with the same name is updated.
#
#   scripts/apply-rulesets.sh [owner/repo]      (default: the repository of the current directory)
#   scripts/apply-rulesets.sh --check [owner/repo]   only list what exists, change nothing
set -euo pipefail
cd "$(dirname "$0")/.."
check=0; [ "${1:-}" = "--check" ] && { check=1; shift; }
repo="${1:-$(gh repo view --json nameWithOwner --jq .nameWithOwner)}"
existing="$(gh api "repos/$repo/rulesets" --jq '.[] | [.id, .name] | @tsv')"
echo "Rulesets now on $repo:"; echo "${existing:-  (none)}"
[ "$check" = 1 ] && exit 0
for f in .github/rulesets/*.json; do
  name="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["name"])' "$f")"
  id="$(printf '%s\n' "$existing" | awk -F'\t' -v n="$name" '$2 == n {print $1}')"
  if [ -n "$id" ]; then
    gh api -X PUT "repos/$repo/rulesets/$id" --input "$f" --silent && echo "updated: $name"
  else
    gh api -X POST "repos/$repo/rulesets" --input "$f" --silent && echo "created: $name"
  fi
done
