#!/bin/sh
# Pictures of the phone from its scripts, side by side: shots.sh OUT SCRIPT...
set -e; cd "$(dirname "$0")/../.."; O=$1; shift; mkdir -p "$O"; B=target/release/sysboard-phone
for s in "$@"; do $B --out "$O" --script "$s" ${LIGHT:+--light} > "$O/$(basename "$s").log" & done; wait
