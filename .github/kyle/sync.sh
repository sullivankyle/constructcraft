#!/usr/bin/env bash
# Kyle's fork upkeep (not part of upstream; lives only on kyle-build):
#   1. fast-forward the fork's main to upstream/main;
#   2. rebase every feat/* branch onto upstream/main (force-with-lease), or retire it once
#      upstream merged it and the latest release contains it;
#   3. rebuild kyle-build = latest upstream release + each feat/* branch's commits cherry-picked
#      + one commit with the kyle layer (this script, the kyle-* workflows, packaging/kyle);
#      pushed only when the tree changed.
# Each failure is written to $FAILURES (one "title<TAB>body" line) and the run goes on; the
# workflow opens an issue per line. DRY_RUN=1 prints the pushes instead of running them.
set -uo pipefail

UPSTREAM_REPO=${UPSTREAM_REPO:-francisreboucas/constructcraft}
FORK_OWNER=${FORK_OWNER:-sullivankyle}
FAILURES=${FAILURES:-$(mktemp)}
SUMMARY=${GITHUB_STEP_SUMMARY:-/dev/stdout}
LAYER=(.github/kyle .github/workflows/kyle-build.yml .github/workflows/kyle-sync.yml packaging/kyle)

say() { printf '%s\n' "$*" | tee -a "$SUMMARY" >&2; }
fail() { printf '%s\t%s\n' "$1" "$2" >> "$FAILURES"; say "FAILED: $1"; }
push() {
  if [[ ${DRY_RUN:-0} == 1 ]]; then say "dry run: git push $*"; else git push "$@"; fi
}

git remote get-url upstream > /dev/null 2>&1 || git remote add upstream "https://github.com/$UPSTREAM_REPO.git"
git fetch --quiet --prune origin '+refs/heads/*:refs/remotes/origin/*' || { fail "kyle-sync: fetch origin" "git fetch origin failed"; exit 0; }
git fetch --quiet --prune --tags upstream '+refs/heads/main:refs/remotes/upstream/main' || { fail "kyle-sync: fetch upstream" "git fetch upstream failed"; exit 0; }

# --- 1. main mirrors upstream/main (fast-forward only; never forced) --------------------------
if [[ $(git rev-parse origin/main) != $(git rev-parse upstream/main) ]]; then
  if git merge-base --is-ancestor origin/main upstream/main; then
    push origin refs/remotes/upstream/main:refs/heads/main && say "main: fast-forwarded to $(git rev-parse --short upstream/main)" \
      || fail "kyle-sync: main push failed" "Pushing upstream/main to the fork's main was refused."
  else
    fail "kyle-sync: main has diverged from upstream" \
      "The fork's main has commits that upstream/main lacks, so it cannot be fast-forwarded. main must stay a mirror: move those commits to a feat/* branch, then reset main to upstream/main."
  fi
else
  say "main: up to date"
fi

# --- the release kyle-build is based on ------------------------------------------------------
release=$(gh release view --repo "$UPSTREAM_REPO" --json tagName --jq .tagName 2> /dev/null)
if [[ -z $release ]] || ! git rev-parse --quiet --verify "refs/tags/$release" > /dev/null; then
  fail "kyle-sync: no upstream release" "Could not read the latest release of $UPSTREAM_REPO (got '$release')."
  exit 0
fi
say "latest release: $release"

# --- 2. feature branches ---------------------------------------------------------------------
# The upstream PR from this fork's branch, merged: its merge commit, else empty.
merged_commit() {
  gh pr list --repo "$UPSTREAM_REPO" --state merged --head "$1" --json headRepositoryOwner,mergeCommit \
    --jq "[.[] | select(.headRepositoryOwner.login == \"$FORK_OWNER\")][0].mergeCommit.oid // empty" 2> /dev/null
}

# Upstream's own branch names: the fork copied them when it was made, and they are not Kyle's.
upstream_branches=$(git ls-remote --heads upstream | sed 's|.*refs/heads/||')

build_features=()
for ref in $(git for-each-ref --format='%(refname:strip=3)' 'refs/remotes/origin/feat/*' | sort); do
  branch=$ref
  if grep -qxF "$branch" <<< "$upstream_branches"; then
    say "$branch: upstream's branch (copied by the fork), skipped"
    continue
  fi
  old=$(git rev-parse "origin/$branch")
  merge=$(merged_commit "$branch")
  if [[ -n $merge ]]; then
    if git merge-base --is-ancestor "$merge" "refs/tags/$release" 2> /dev/null; then
      tag="retired/${branch#feat/}"
      push origin "$old:refs/tags/$tag" && push origin --delete "$branch" \
        && say "$branch: merged upstream and in $release; retired (kept as tag $tag)" \
        || fail "kyle-sync: could not retire $branch" "Upstream merged $branch ($merge) and $release has it, but deleting the branch failed."
    else
      say "$branch: merged upstream ($merge), not yet released; kept in kyle-build as is"
      build_features+=("$branch")
    fi
    continue
  fi
  build_features+=("$branch")
  if git merge-base --is-ancestor upstream/main "$old"; then
    say "$branch: already on upstream/main"
    continue
  fi
  git checkout --quiet --detach "$old"
  if git rebase --quiet upstream/main > /dev/null 2>&1; then
    git update-ref "refs/kyle/$branch" HEAD # step 3 builds from the rebased tip
    push --force-with-lease="refs/heads/$branch:$old" origin "HEAD:refs/heads/$branch" \
      && say "$branch: rebased onto upstream/main" \
      || fail "kyle-sync: push of rebased $branch failed" "The rebase was clean but the push was refused (someone pushed meanwhile?)."
  else
    files=$(git diff --name-only --diff-filter=U | paste -sd ' ' -)
    git rebase --abort
    fail "kyle-sync: $branch does not rebase onto upstream/main" \
      "Rebasing $branch ($old) onto upstream/main ($(git rev-parse --short upstream/main)) conflicts in: $files.\n\nThe branch was left as it was. Fix: rebase it locally (git rerere is on), run the checks, push with --force-with-lease."
  fi
done

# --- 3. kyle-build = release + features + kyle layer -----------------------------------------
current=$(git rev-parse origin/kyle-build)
git checkout --quiet --detach "refs/tags/$release"
included=()
for branch in "${build_features[@]}"; do
  # The tip rebased in step 2, else the fork's.
  tip=$(git rev-parse --quiet --verify "refs/kyle/$branch" || git rev-parse "origin/$branch")
  base=$(git merge-base "$tip" upstream/main)
  before=$(git rev-parse HEAD)
  if git cherry-pick --empty=drop "$base..$tip" > /dev/null 2>&1; then
    included+=("$branch")
    say "kyle-build: + $branch ($(git rev-list --count "$base..$tip") commits)"
  else
    files=$(git diff --name-only --diff-filter=U | paste -sd ' ' -)
    git cherry-pick --abort
    git reset --quiet --hard "$before"
    fail "kyle-sync: $branch does not apply to $release" \
      "Cherry-picking $branch onto the release $release conflicts in: $files.\n\nkyle-build was not updated (it keeps its last good build). Fix: make the branch apply to $release too, or say in this issue to leave it out of kyle-build."
  fi
done
if [[ ${#included[@]} -ne ${#build_features[@]} ]]; then
  say "kyle-build: not updated (a feature does not apply)"
  exit 0
fi
# The layer as the current kyle-build has it (each path on its own: one may not exist yet).
for path in "${LAYER[@]}"; do
  git checkout --quiet "$current" -- "$path" 2> /dev/null || true
done
git commit --quiet -m "kyle-build: workflows and packaging (kyle layer)" \
  -m "Base: $release. Features: ${included[*]:-none}." || { fail "kyle-sync: layer commit failed" "Could not commit the kyle layer."; exit 0; }
if [[ $(git rev-parse 'HEAD^{tree}') == $(git rev-parse "$current^{tree}") ]]; then
  say "kyle-build: unchanged ($release + ${included[*]:-no features})"
else
  push --force-with-lease="refs/heads/kyle-build:$current" origin HEAD:refs/heads/kyle-build \
    && say "kyle-build: rebuilt on $release with ${included[*]:-no features}; the push starts the Kyle build workflow" \
    || fail "kyle-sync: kyle-build push failed" "The rebuild was clean but pushing kyle-build was refused."
fi
