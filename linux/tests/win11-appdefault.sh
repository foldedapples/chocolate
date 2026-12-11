#!/usr/bin/env bash
# Tests linux/common.sh: larp_has_win11_appdefault, which linux/run.sh asks
# before it writes Wine's per-program "Version"="win11" for chocolate.exe. The
# check must look under the same program name run.sh writes, or run.sh writes
# the key again (another umu-run) on every AMD launch.
#
#   ./linux/tests/win11-appdefault.sh
#
# LINUX_SRC=<dir with common.sh> tests another copy of the scripts.
#
# No `set -e`: a failed assertion must not stop the ones after it.
set -uo pipefail

TESTS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
LINUX_SRC="${LINUX_SRC:-$TESTS_DIR/..}"

WORK="$(cd "$(mktemp -d)" && pwd -P)"
trap 'rm -rf "$WORK"' EXIT

FAILED=0

# Prints yes when the check finds Windows 11 for chocolate.exe in user.reg $1.
has_win11() {
  if bash -c 'source "$1"; larp_has_win11_appdefault "$2"' _ "$LINUX_SRC/common.sh" "$1"; then
    echo yes
  else
    echo no
  fi
}

assert_eq() {
  local what="$1" expected="$2" actual="$3"
  if [[ "$expected" == "$actual" ]]; then
    printf 'ok: %s\n' "$what"
  else
    printf 'FAIL: %s\n  expected: %s\n  actual:   %s\n' "$what" "$expected" "$actual" >&2
    FAILED=1
  fi
}

# user.reg as Wine writes it: doubled backslashes in key names, a timestamp
# after the closing bracket.
reg() {
  local file="$WORK/$1"
  shift
  {
    printf 'WINE REGISTRY Version 2\n;; All keys relative to \\\\User\\\\S-1-5-21-0-0-0-1000\n\n'
    printf '%s\n' "$@"
  } > "$file"
  printf '%s\n' "$file"
}

# The key linux/run.sh writes (reg add 'HKCU\Software\Wine\AppDefaults\chocolate.exe').
written_by_run_sh="$(grep -o "AppDefaults\\\\[A-Za-z0-9_.-]*\\.exe" "$LINUX_SRC/run.sh" | head -n 1)"
assert_eq "run.sh writes the key for chocolate.exe" 'AppDefaults\chocolate.exe' "$written_by_run_sh"

assert_eq "chocolate.exe set to win11 is found" yes "$(has_win11 "$(reg ok.reg \
  '[Software\\Wine\\AppDefaults\\chocolate.exe] 1765400000' \
  '#time=1dc6a0b2c3d4e5f' \
  '"Version"="win11"')")"

assert_eq "key name case does not matter" yes "$(has_win11 "$(reg case.reg \
  '[Software\\Wine\\AppDefaults\\Chocolate.EXE] 1765400000' \
  '"Version"="win11"')")"

assert_eq "the old larp.exe key alone does not count" no "$(has_win11 "$(reg larp.reg \
  '[Software\\Wine\\AppDefaults\\larp.exe] 1765400000' \
  '"Version"="win11"')")"

assert_eq "another Windows version is not win11" no "$(has_win11 "$(reg win10.reg \
  '[Software\\Wine\\AppDefaults\\chocolate.exe] 1765400000' \
  '"Version"="win10"')")"

assert_eq "win11 under the next key is not chocolate.exe's" no "$(has_win11 "$(reg next.reg \
  '[Software\\Wine\\AppDefaults\\chocolate.exe] 1765400000' \
  '"Other"="1"' \
  '' \
  '[Software\\Wine\\AppDefaults\\other.exe] 1765400000' \
  '"Version"="win11"')")"

assert_eq "a missing user.reg is not win11" no "$(has_win11 "$WORK/absent.reg")"

exit "$FAILED"
