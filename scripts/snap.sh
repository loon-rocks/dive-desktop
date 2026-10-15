#!/usr/bin/env bash
set -euo pipefail

folder="$HOME/Library/Application Support/cool.davis.loondive/screenshots"
live="$folder/live"
limit="${SNAP_TIMEOUT:-60}"

case "${1:-}" in
  "") request=$'[[shot]]\nname = "now"' ;;
  -) request="$(cat)" ;;
  *) if [[ -f "$1" ]]; then request="$(cat "$1")"; else request="$1"; fi ;;
esac

mkdir -p "$folder"
rm -f "$live/done"
printf '%s\n' "$request" > "$folder/request.toml.partial"
mv "$folder/request.toml.partial" "$folder/request.toml"

for _ in $(seq $((limit * 4))); do
  if [[ -f "$live/done" ]]; then
    if [[ -s "$live/done" ]]; then
      cat "$live/done" >&2
      exit 1
    fi
    find "$live" -name '*.png' | sort
    exit 0
  fi
  sleep 0.25
done

rm -f "$folder/request.toml"
echo "No running dev build picked up the request in ${limit}s. Is mise run dev running?" >&2
exit 1
