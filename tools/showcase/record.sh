#!/usr/bin/env bash
# Record a showcase scene and encode it as a GIF.
#
# Usage: tools/showcase/record.sh <scene>   (e.g. interactive)
#
# A scene is a timeline file `tools/showcase/<scene>.txt` (format documented in
# `tools/showcase/README.md`) with a few metadata comments:
#   # example: <example package>      (required)
#   # args: <example arguments>       (optional)
#   # gif: <fps> <width> <quality>    (optional, default: 20 720 70)
# Frames are written to target/showcase/<scene>/ and the GIF to media/<scene>.gif.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SCENE="${1:?usage: $0 <scene>}"
SCRIPT="$ROOT/tools/showcase/$SCENE.txt"
[[ -f "$SCRIPT" ]] || { echo "no timeline $SCRIPT" >&2; exit 1; }

meta() { sed -n "s/^# $1: *//p" "$SCRIPT" | head -n1; }
EXAMPLE="$(meta example)"
[[ -n "$EXAMPLE" ]] || { echo "$SCRIPT: missing '# example:' line" >&2; exit 1; }
ARGS="$(meta args)"
read -r FPS WIDTH QUALITY <<<"$(meta gif)" || true
FPS="${FPS:-20}"; WIDTH="${WIDTH:-720}"; QUALITY="${QUALITY:-70}"
OUT="$ROOT/target/showcase/$SCENE"

cd "$ROOT"
# The examples are packages of the workspace, each with a binary of the same name.
cargo build -j 2 -p "$EXAMPLE"
BIN="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')/debug/$EXAMPLE"

# `copy` actions are relative to the repository root. The files they overwrite are saved
# here and put back afterwards, whatever happens to the example.
BACKUP="$(mktemp -d)"
DESTS=()
while read -r dst; do
    [[ -f "$dst" ]] || continue
    DESTS+=("$dst")
    mkdir -p "$BACKUP/$(dirname "$dst")"
    cp -p "$dst" "$BACKUP/$dst"
done < <(sed -n 's/#.*//; s/^ *[0-9.]\+ \+copy \+[^ ]\+ \+\([^ ]\+\).*/\1/p' "$SCRIPT" | sort -u)
restore() {
    for dst in "${DESTS[@]}"; do cmp -s "$BACKUP/$dst" "$dst" || cp -p "$BACKUP/$dst" "$dst"; done
    rm -rf "$BACKUP"
}
trap restore EXIT

# shellcheck disable=SC2086
SHOWCASE="$SCRIPT" SHOWCASE_OUT="$OUT" "$BIN" $ARGS

mkdir -p "$ROOT/media"
"$ROOT/tools/showcase/make_gif.sh" "$OUT" "$ROOT/media/$SCENE.gif" "$FPS" "$WIDTH" "$QUALITY"
