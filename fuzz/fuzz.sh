#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
#
# Runs the fuzz targets. The Fuzz workflow calls this script, so a run on a
# developer's machine does what CI does.
#
#   fuzz/fuzz.sh replay
#       Runs every file of the committed corpus, fuzz/corpus/<target>/,
#       through its target, once. Nothing is generated, so the result is the
#       same every time. Fails if a target has no corpus or if any file makes
#       a target fail.
#
#   fuzz/fuzz.sh run <seconds> [<work-dir>]
#       Fuzzes every target for <seconds>, one after the other. Inputs the
#       fuzzer finds go to <work-dir>/<target>/ (default: target/fuzz-corpus;
#       a relative path is taken from the root of the repository). The
#       committed corpus is read as a starting point and never written to.
#       Every target gets its time, also when an earlier one failed. The
#       exit status is 1 if any target failed; the input that made it fail is
#       then in fuzz/artifacts/<target>/.
#
# FUZZ_TARGETS, if set, names the targets to run, separated by spaces. The
# default is every target.
#
# The script needs cargo-fuzz and a nightly toolchain. To use a nightly
# toolchain that is not the default one, set RUSTUP_TOOLCHAIN:
#
#   RUSTUP_TOOLCHAIN=nightly-2026-12-06 fuzz/fuzz.sh replay

set -euo pipefail

# Every path below is relative to the repository root.
cd "$(dirname "$0")/.."

# Prints the comment at the top of this file, from its fourth line on.
usage() {
  awk 'NR > 3 && /^#/ { sub(/^# ?/, ""); print; next } NR > 3 { exit }' fuzz/fuzz.sh >&2
  exit 2
}

# Options for a timed run. An input is at most 4096 bytes, and one that takes
# more than 60 seconds counts as a failure.
readonly max_len=4096
readonly timeout=60
readonly logs=target/fuzz-logs

in_github_actions() {
  [ "${GITHUB_ACTIONS:-}" = "true" ]
}

group() {
  if in_github_actions; then echo "::group::$1"; else echo "== $1"; fi
}

end_group() {
  if in_github_actions; then echo "::endgroup::"; fi
}

summary() {
  echo "$1"
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then echo "$1" >> "$GITHUB_STEP_SUMMARY"; fi
}

prepare() {
  if ! rustc --version | grep -q nightly; then
    echo "error: the fuzz targets need a nightly toolchain, and this is $(rustc --version)." >&2
    echo "Set RUSTUP_TOOLCHAIN to the toolchain that .github/workflows/fuzz.yml pins." >&2
    exit 2
  fi
  if ! cargo fuzz --version > /dev/null 2>&1; then
    echo "error: cargo-fuzz is not installed. fuzz/README.md says how to install it." >&2
    exit 2
  fi
  # cargo-fuzz has no --locked option. This fails if fuzz/Cargo.lock is not
  # what the manifests resolve to, before anything is built with it.
  cargo metadata --manifest-path fuzz/Cargo.toml --locked --format-version 1 > /dev/null

  all_targets="$(cargo fuzz list)"
  targets="${FUZZ_TARGETS:-$all_targets}"
  local target
  for target in $targets; do
    if ! echo "$all_targets" | grep -qx -- "$target"; then
      echo "error: there is no fuzz target named $target" >&2
      exit 2
    fi
  done
  mkdir -p "$logs"
}

replay() {
  prepare
  local failed="" target file count
  summary "### Replay of the committed corpus"
  summary ""
  summary "| Target | Files | Result |"
  summary "|---|---|---|"
  for target in $targets; do
    local files=()
    for file in "fuzz/corpus/$target"/*; do
      if [ -f "$file" ]; then files+=("$file"); fi
    done
    count="${#files[@]}"
    if [ "$count" -eq 0 ]; then
      echo "error: fuzz/corpus/$target/ has no files; every target needs a committed corpus" >&2
      summary "| \`$target\` | 0 | no corpus |"
      failed="$failed $target"
      continue
    fi
    group "Replay $target: $count files"
    # With files and no directory, libFuzzer runs each file once and stops.
    if cargo fuzz run "$target" "${files[@]}" 2>&1 | tee "$logs/$target.replay.log"; then
      end_group
      # libFuzzer prints one such line for each file it ran.
      local executed
      executed="$(grep -c '^Executed ' "$logs/$target.replay.log" || true)"
      if [ "$executed" -eq "$count" ]; then
        summary "| \`$target\` | $count | passed |"
      else
        echo "error: $target: $count files were given and $executed were run" >&2
        summary "| \`$target\` | $count | only $executed run |"
        failed="$failed $target"
      fi
    else
      end_group
      summary "| \`$target\` | $count | failed |"
      failed="$failed $target"
    fi
  done
  if [ -n "$failed" ]; then
    echo "error: the replay failed for:$failed" >&2
    exit 1
  fi
  echo "The committed corpus of every target ran without a failure."
}

run() {
  local seconds="$1" work="${2:-target/fuzz-corpus}"
  case "$seconds" in
    '' | *[!0-9]*) usage ;;
  esac
  prepare
  local failed="" target executed
  summary "### Fuzzing for $seconds seconds per target"
  summary ""
  summary "| Target | Inputs run | Result |"
  summary "|---|---|---|"
  for target in $targets; do
    mkdir -p "$work/$target"
    group "Fuzz $target for $seconds seconds"
    # libFuzzer writes what it finds to the first directory and only reads
    # the second, the committed corpus.
    if cargo fuzz run "$target" "$work/$target" "fuzz/corpus/$target" -- \
      -max_total_time="$seconds" -max_len="$max_len" -timeout="$timeout" \
      -print_final_stats=1 2>&1 | tee "$logs/$target.run.log"; then
      result="no failure"
      # Minimize the work corpus so cached nightly corpora do not grow
      # unboundedly across runs.
      if [ -n "$(find "$work/$target" -maxdepth 1 -type f -print -quit)" ]; then
        local merged="$work/$target.merged"
        rm -rf "$merged"
        mkdir -p "$merged"
        if cargo fuzz run "$target" "$merged" "$work/$target" -- \
          -merge=1 -max_len="$max_len" -timeout="$timeout" \
          > "$logs/$target.merge.log" 2>&1 \
          && [ -n "$(find "$merged" -maxdepth 1 -type f -print -quit)" ]; then
          rm -rf "$work/$target"
          mv "$merged" "$work/$target"
        else
          rm -rf "$merged"
        fi
      fi
    else
      result="FAILED"
      failed="$failed $target"
    fi
    end_group
    executed="$(sed -n 's/^stat::number_of_executed_units: *//p' "$logs/$target.run.log")"
    summary "| \`$target\` | ${executed:-unknown} | $result |"
  done
  if [ -n "$failed" ]; then
    summary ""
    for target in $failed; do
      summary "\`$target\` failed. The input is in \`fuzz/artifacts/$target/\`; run it again with \`cargo fuzz run $target <file>\`."
    done
    exit 1
  fi
}

case "${1:-}" in
  replay)
    [ "$#" -eq 1 ] || usage
    replay
    ;;
  run)
    [ "$#" -eq 2 ] || [ "$#" -eq 3 ] || usage
    run "${2}" "${3:-}"
    ;;
  *)
    usage
    ;;
esac
