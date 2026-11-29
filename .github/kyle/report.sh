#!/usr/bin/env bash
# Open an issue on the fork for each line of $1 ("title<TAB>body"; \n in the body is a newline).
# An open issue with the same title gets a comment instead, so a failure that repeats every day
# stays one issue. Needs GH_TOKEN with issues: write, and GITHUB_REPOSITORY.
set -uo pipefail
file=$1
[[ -s $file ]] || exit 0
run="$GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID"
gh label create kyle-sync --repo "$GITHUB_REPOSITORY" --color B60205 \
  --description "Fork upkeep failed (kyle-sync / kyle-build); needs a fix" 2> /dev/null || true
while IFS=$'\t' read -r title body; do
  [[ -n $title ]] || continue
  text=$(printf '%b\n\nRun: %s' "$body" "$run")
  number=$(gh issue list --repo "$GITHUB_REPOSITORY" --state open --label kyle-sync --limit 100 \
    --json number,title --jq ".[] | select(.title == \"${title//\"/\\\"}\") | .number" | head -n 1)
  if [[ -n $number ]]; then
    gh issue comment "$number" --repo "$GITHUB_REPOSITORY" --body "Still failing. $text"
  else
    gh issue create --repo "$GITHUB_REPOSITORY" --label kyle-sync --title "$title" --body "$text"
  fi
done < "$file"
