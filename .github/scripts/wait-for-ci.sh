#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# The release gate: never build a tag from a commit CI hasn't proven.
#
# On 2026-12-28 the 0.1.10 tag was cut while CI was still running, so a
# Rust compile error, three Kotlin errors and two Android unit-test
# failures each surfaced only after the tag, every one costing a
# 25-50 minute build cycle: five hours for one update. This gate runs
# first in release.yml and turns that into minutes:
#
#   CI green for this commit   -> proceed (its main-branch build also
#                                 populated the sccache the release
#                                 restores, so waiting is what makes
#                                 the release fast as well as safe)
#   CI still running           -> wait for it, up to an hour
#   CI red                     -> abort now, naming the failed jobs;
#                                 fix on main, wait for green, re-tag
#   no CI run for this commit  -> abort after a short grace period;
#                                 the commit was never pushed to main
#                                 (or only as docs), so nothing tested it
#
# "Green" means the essential jobs succeeded and no job failed, with one
# exception: macOS jobs may be cancelled (the runners get cancelled
# often enough that 0.1.9 sat in their queue for over an hour) because
# the release already tolerates a missing DMG. A macOS job that actually
# fails still aborts: that can be a real code problem.
#
# Needs GH_TOKEN with actions: read. Overrides for tests:
# WAIT_CI_POLL_SECONDS, WAIT_CI_MAX_SECONDS, WAIT_CI_GRACE_SECONDS, GH_BIN.
set -euo pipefail

repo="${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"
sha="${GITHUB_SHA:?GITHUB_SHA is not set}"
gh_bin="${GH_BIN:-gh}"
poll="${WAIT_CI_POLL_SECONDS:-30}"
max_wait="${WAIT_CI_MAX_SECONDS:-3600}"
grace="${WAIT_CI_GRACE_SECONDS:-300}"

# The jobs that must have built and tested this commit. If CI renames
# one, the gate fails closed and says so, rather than waving it through.
essential=(
  "Preflight"
  "Windows app (x64)"
  "Windows app (x64) checks"
  "Android app"
  "Core (ubuntu-latest)"
  "Core (windows-latest)"
)

fail() {
  echo "::error::$1"
  exit 1
}

deadline=$((SECONDS + max_wait))
grace_deadline=$((SECONDS + grace))
announced=""

while :; do
  if ! run=$("$gh_bin" api \
    "repos/$repo/actions/workflows/ci.yml/runs?head_sha=$sha&per_page=20" \
    --jq '[.workflow_runs[]
           | select(.head_branch == "main"
                    and (.event == "push" or .event == "workflow_dispatch"))]
          | sort_by(.created_at) | last
          | if . then "\(.id) \(.status) \(.conclusion // "-") \(.html_url)"
            else empty end'); then
    fail "could not query CI runs for ${sha:0:7} (token needs actions: read); refusing to build an unproven commit blind."
  fi

  if [ -z "$run" ]; then
    if [ "$SECONDS" -ge "$grace_deadline" ]; then
      fail "no CI run on main for commit ${sha:0:7}: it was never pushed to main (or CI never started), so nothing has built or tested it. Push it to main, wait for CI to go green, then move the tag to that commit and push the tag again. Never tag a commit CI hasn't proven."
    fi
    [ -n "$announced" ] || echo "No CI run for ${sha:0:7} yet; waiting up to ${grace}s for one to appear..."
    announced=1
  else
    read -r run_id status conclusion url <<<"$run"
    if [ "$status" != "completed" ]; then
      if [ "$SECONDS" -ge "$deadline" ]; then
        fail "CI for ${sha:0:7} is still $status after ${max_wait}s ($url). Nothing was built. Re-run this release workflow once CI finishes, or move the tag to a commit CI already proved."
      fi
      echo "CI for ${sha:0:7} is $status ($url); waiting for it before building anything..."
    else
      jobs=$("$gh_bin" api "repos/$repo/actions/runs/$run_id/jobs?per_page=100" \
        --jq '.jobs[] | "\(.name)\t\(.conclusion // "-")"')
      problems=""
      for name in "${essential[@]}"; do
        # Every job with this name: a matrix stub and the real job share
        # names in ci.yml, so one success beside a skipped namesake is
        # not proof the code was built.
        conclusions=$(awk -F'\t' -v n="$name" '$1 == n {print $2}' <<<"$jobs")
        if [ -z "$conclusions" ]; then
          problems+="essential CI job '$name' not found (renamed? update .github/scripts/wait-for-ci.sh); "
          continue
        fi
        while IFS= read -r job_conclusion; do
          [ "$job_conclusion" = "success" ] && continue
          problems+="essential CI job '$name' ended '$job_conclusion' (skipped means CI never built this code, e.g. a docs-only push); "
        done <<<"$conclusions"
      done
      # Any real failure aborts, macOS included. A cancelled job aborts
      # too, except a macOS one: the release already survives a missing
      # DMG, but a cancelled Linux or Android job is code CI never
      # proved, exactly what this gate exists to refuse.
      while IFS=$'\t' read -r name job_conclusion; do
        case "$job_conclusion" in
          failure)
            case " ${essential[*]} " in
              *" $name "*) ;;  # already named above
              *) problems+="CI job '$name' failed; " ;;
            esac
            ;;
          cancelled)
            case "$name" in
              "macOS app"|"macOS app (release build)"|"Core (macos-latest)") ;;
              *) problems+="CI job '$name' was cancelled, so CI never proved it; " ;;
            esac
            ;;
        esac
      done <<<"$jobs"
      if [ -n "$problems" ]; then
        fail "CI is not green for ${sha:0:7} ($url): $problems Fix it on main, wait for CI to go green on the fixed commit, then move the tag there and push it again. The release built nothing, on purpose: a red commit found here costs minutes, found after the tag it costs hours."
      fi
      if [ "$conclusion" != "success" ]; then
        echo "::warning::CI for ${sha:0:7} concluded '$conclusion' ($url), but every essential job succeeded and nothing failed outside cancelled macOS jobs; proceeding."
      fi
      echo "CI is green for ${sha:0:7} ($url); building the release from a proven commit."
      exit 0
    fi
  fi
  sleep "$poll"
done
