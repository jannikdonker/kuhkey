#!/usr/bin/env bash
# puts the playwright reports of the Rust workflow on github pages, used by .github/workflows/e2e-report.yml
#
#   check      does the Rust run RUN_ID (RUN_EVENT, RUN_BRANCH) change the site? writes publish=true|false to $GITHUB_OUTPUT
#   site DIR   builds the site: main's report at the root, every failing pr under pr-<number>/
#   links      writes the report links into the run summary + a comment on every failing pr (needs SITE_URL)
#
# the site is built from the e2e-report artifacts every time, so it needs no state of its own.
# needs gh + jq, GH_TOKEN and GH_REPO (owner/repo)
set -euo pipefail

E2E_JOB="E2E (Windows)" # job name in rust.yml
ARTIFACT="e2e-report"   # artifact name in rust.yml
# what site found out about each pr, for links: number, failed|passed, commit, run url
PRS_FILE=${PRS_FILE:-${RUNNER_TEMP:-/tmp}/e2e-prs.tsv}

# does the run have a (not expired) e2e report?
has_report() {
  local count
  count=$(gh api "repos/$GH_REPO/actions/runs/$1/artifacts" \
    --jq "[.artifacts[] | select(.name == \"$ARTIFACT\" and (.expired | not))] | length")
  [ "$count" -gt 0 ]
}

# newest finished Rust run with an e2e report on this branch + event: "<id> <commit> <url>"
report_run() {
  local id sha url
  while read -r id sha url <&3; do
    if has_report "$id"; then
      echo "$id $sha $url"
      return
    fi
  done 3< <(gh run list --workflow rust.yml --branch "$1" --event "$2" --status completed --limit 20 \
    --json databaseId,headSha,url --jq '.[] | "\(.databaseId) \(.headSha) \(.url)"')
}

# success / failure of the e2e job in a run
e2e_result() {
  gh api "repos/$GH_REPO/actions/runs/$1/jobs" --jq ".jobs[] | select(.name == \"$E2E_JOB\") | .conclusion"
}

# open prs from branches of this repo, forks could put anything in their report: "<number> <branch>"
open_prs() {
  gh pr list --state open --limit 100 --json number,headRefName,isCrossRepository \
    --jq '.[] | select(.isCrossRepository | not) | "\(.number) \(.headRefName)"'
}

# our report comment on a pr: "<id> <failed|passed>", empty if there is none
report_comment() {
  gh api "repos/$GH_REPO/issues/$1/comments" --paginate --jq '.[]
    | select(.user.login == "github-actions[bot]" and (.body | startswith("<!-- e2e-report:")))
    | "\(.id) \(.body | capture("^<!-- e2e-report:(?<state>[a-z]+)").state)"' | tail -n 1
}

cmd_check() {
  local publish=false pr state
  if [ "$RUN_EVENT" = workflow_dispatch ]; then
    publish=true
  elif ! has_report "$RUN_ID"; then
    echo "e2e didnt run, nothing new for the site"
  elif [ "$RUN_EVENT" = push ] && [ "$RUN_BRANCH" = main ]; then
    publish=true
  elif [ "$RUN_EVENT" = pull_request ]; then
    pr=$(open_prs | awk -v branch="$RUN_BRANCH" '$2 == branch && !found { print $1; found = 1 }')
    if [ -z "$pr" ]; then
      echo "no open pr for $RUN_BRANCH"
    elif [ "$(e2e_result "$RUN_ID")" != success ]; then
      echo "e2e of #$pr failed, publish its report"
      publish=true
    else
      state=$(report_comment "$pr" | cut -d' ' -f2)
      if [ "$state" = failed ]; then
        echo "e2e of #$pr passes again, take its old report down"
        publish=true
      else
        echo "e2e of #$pr passed"
      fi
    fi
  fi
  echo "publish=$publish" | tee -a "${GITHUB_OUTPUT:-/dev/null}"
}

cmd_site() {
  local dir=$1 id sha url num branch
  rm -rf "$dir"
  mkdir -p "$dir"
  : > "$PRS_FILE"

  read -r id sha url <<< "$(report_run main push)"
  if [ -n "$id" ]; then
    echo "main: report of $url"
    gh run download "$id" -n "$ARTIFACT" -D "$dir"
  else
    echo "main: no report"
    echo '<!doctype html><title>kuhkey e2e</title><p>No e2e report from main yet.</p>' > "$dir/index.html"
  fi

  while read -r num branch <&3; do
    read -r id sha url <<< "$(report_run "$branch" pull_request)"
    if [ -z "$id" ]; then
      echo "#$num: no report"
    elif [ "$(e2e_result "$id")" != success ]; then
      echo "#$num: failed, report of $url"
      gh run download "$id" -n "$ARTIFACT" -D "$dir/pr-$num"
      printf '%s\tfailed\t%s\t%s\n' "$num" "$sha" "$url" >> "$PRS_FILE"
    else
      echo "#$num: passed"
      printf '%s\tpassed\t%s\t%s\n' "$num" "$sha" "$url" >> "$PRS_FILE"
    fi
  done 3< <(open_prs)
}

cmd_links() {
  local site=${SITE_URL:?}
  site=${site%/}
  local num state sha url id old body summary="${GITHUB_STEP_SUMMARY:-/dev/null}"

  echo "### 🎭 E2E report → $site/" >> "$summary"

  while IFS=$'\t' read -r num state sha url <&3; do
    read -r id old <<< "$(report_comment "$num")"
    if [ "$state" = failed ]; then
      echo "- #$num failed → $site/pr-$num/" >> "$summary"
      body="<!-- e2e-report:failed -->
### ❌ E2E failed

Report with the videos, screenshot and trace of the failed test: **$site/pr-$num/**

Commit ${sha:0:7} · [Rust run]($url)"
    elif [ "$old" = failed ]; then
      body="<!-- e2e-report:passed -->
### ✅ E2E passes again

Since commit ${sha:0:7}, so the failed report is taken down."
    else
      continue
    fi

    # one comment per pr that gets updated, so it doesnt spam the pr
    if [ -z "$id" ]; then
      echo "#$num: new comment"
      gh api "repos/$GH_REPO/issues/$num/comments" -f body="$body" > /dev/null
    elif [ "$(gh api "repos/$GH_REPO/issues/comments/$id" --jq .body)" != "$body" ]; then
      echo "#$num: update comment"
      gh api -X PATCH "repos/$GH_REPO/issues/comments/$id" -f body="$body" > /dev/null
    fi
  done 3< "$PRS_FILE"
}

case "${1:-}" in
  check) cmd_check ;;
  site) cmd_site "${2:?site needs a folder}" ;;
  links) cmd_links ;;
  *)
    echo "usage: $0 check | site DIR | links" >&2
    exit 1
    ;;
esac
