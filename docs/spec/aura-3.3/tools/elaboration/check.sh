#!/usr/bin/env bash
# Runs `veraic check` on the elaborations of this directory. Usage: check.sh [VERAIC]
# The examples must be accepted, and each rejected file must be rejected with the code in its first line.
cd "$(dirname "$0")" || exit 2
veraic="${1:-../../../../../target/release/veraic}"
if ! "$veraic" check prelude.verai examples.verai; then echo "examples.verai: not accepted"; exit 1; fi
for f in rejected-*.verai; do
  code=$(sed -n '1s/^-- \(E-[0-9]*\):.*/\1/p' "$f")
  if out=$("$veraic" check prelude.verai examples.verai "$f" 2>&1); then echo "$f: accepted"; exit 1; fi
  if [ -z "$code" ] || ! grep -q "$f.*$code" <<<"$out"; then echo "$f: not rejected with ${code:-a stated code}"; echo "$out"; exit 1; fi
done
echo "ALL OK"
