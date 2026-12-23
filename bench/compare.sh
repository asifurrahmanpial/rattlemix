#!/bin/bash
# compare.sh DIR [BIN]: runs Repomix and rattlemix on DIR and checks that the outputs are byte-identical.
# Exits 0 when they match and 1 when they differ. REPOMIX_PREFIX is the npm prefix that holds
# Repomix (default ~/repomix-baseline).
set -u
if [ $# -lt 1 ]; then echo "usage: compare.sh DIR [BIN]" >&2; exit 2; fi
dir=$1; bin=$(realpath "${2:-./rattlemix}")
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
ref=$tmp/ref.xml; mine=$tmp/mine.xml
if ! (cd "$dir" && npx --prefix "${REPOMIX_PREFIX:-$HOME/repomix-baseline}" repomix --no-security-check --no-git-sort-by-changes --stdout . > "$ref" 2> "$tmp/ref.err"); then
  echo "Repomix failed:" >&2; cat "$tmp/ref.err" >&2; exit 2
fi
(cd "$dir" && "$bin" --stdout . > "$mine") || { echo "rattlemix failed" >&2; exit 2; }
if cmp -s "$ref" "$mine"; then echo "IDENTICAL $(wc -c < "$ref") bytes"; exit 0; fi
echo "DIFFER ref=$(wc -c < "$ref") mine=$(wc -c < "$mine")"
grep -o '<file path="[^"]*"' "$ref" | sed 's/<file path="//;s/"$//' > "$tmp/ref.files"
grep -o '<file path="[^"]*"' "$mine" | sed 's/<file path="//;s/"$//' > "$tmp/mine.files"
echo "files ref=$(wc -l < "$tmp/ref.files") mine=$(wc -l < "$tmp/mine.files")"
diff <(sort "$tmp/ref.files") <(sort "$tmp/mine.files") | head -20
echo "--- order diff:"; diff "$tmp/ref.files" "$tmp/mine.files" | head -10
echo "--- first byte diff:"; cmp "$ref" "$mine" | head -2
exit 1
