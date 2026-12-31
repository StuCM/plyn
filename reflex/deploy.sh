#!/bin/sh
# Put a finished Reflex build on the TV, from your own computer.
#
#   sh reflex/deploy.sh            newest finished build: download, install, open
#   sh reflex/deploy.sh wait       the same, once the build now running has finished
#   sh reflex/deploy.sh 123456789  that build (the number in its GitHub address)
#   sh reflex/deploy.sh some.ipk   a package already on this computer
#   sh reflex/deploy.sh list       the last builds
#   sh reflex/deploy.sh open       open the app; `close` closes it
#
#   TV=lounge sh reflex/deploy.sh  a TV with another name in ares-setup-device
#
# GitHub builds the package on every push, so nothing is compiled here.
set -eu

REPO=StuCM/plyn
APP=com.stucm.reflex
TV="${TV:-tv}"
RUNS="repos/$REPO/actions/workflows/reflex.yml/runs?branch=reflex"

die() { echo "  $*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || die "$1 is missing: $2"; }
need_ares() { need ares-install "npm i -g @webosose/ares-cli"; }
need_gh() {
  need gh "https://cli.github.com, then: gh auth login"
  need unzip "install it with your package manager"
}

put() {
  echo "  installing $(basename "$1") on $TV"
  ares-install -d "$TV" "$1"
  ares-launch -d "$TV" "$APP"
}

download() {
  run="$1"
  art="$(gh api "repos/$REPO/actions/runs/$run/artifacts" \
    --jq '[.artifacts[] | select(.name == "reflex" and (.expired | not))][0].id // empty')"
  [ -n "$art" ] || die "build $run has no package: it failed, is still running, or is over 90 days old"
  echo "  downloading build $run"
  gh api "repos/$REPO/actions/artifacts/$art/zip" > "$TMP/reflex.zip"
  unzip -q -j "$TMP/reflex.zip" '*.ipk' -d "$TMP"
}

newest() { gh api "$RUNS&status=success&per_page=1" --jq '.workflow_runs[0].id // empty'; }

wait_for_newest() {
  while :; do
    now="$(gh api "$RUNS&per_page=1" --jq '.workflow_runs[0] | "\(.id) \(.status) \(.conclusion)"')"
    case "$now" in
      *" completed success") echo "${now%% *}"; return ;;
      *" completed "*) die "the newest build did not succeed: https://github.com/$REPO/actions/runs/${now%% *}" ;;
    esac
    echo "  build ${now%% *} is still running" >&2
    sleep 30
  done
}

case "${1:-}" in
  list)
    need_gh
    gh api "$RUNS&per_page=8" \
      --jq '.workflow_runs[] | "\(.id)  \(.conclusion // .status)  \(.created_at)  \(.display_title)"'
    exit ;;
  open) need_ares; ares-launch -d "$TV" "$APP"; exit ;;
  close) need_ares; ares-launch -d "$TV" --close "$APP"; exit ;;
  *.ipk) need_ares; [ -f "$1" ] || die "no such file: $1"; put "$1"; exit ;;
esac

case "${1:-}" in
  '' | wait) ;;
  *[!0-9]*) die "unknown command: $1 (the commands are at the top of $0)" ;;
esac

need_ares
need_gh
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
case "${1:-}" in
  '') run="$(newest)" ;;
  wait) run="$(wait_for_newest)" ;;
  *) run="$1" ;;
esac
[ -n "$run" ] || die "no finished build found"
download "$run"
put "$TMP"/*.ipk
