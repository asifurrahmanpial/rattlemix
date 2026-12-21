#!/bin/bash
# compare.sh DIR [BIN]: runs Repomix and rattlemix on DIR and checks that the outputs are byte-identical.
set -u
dir=$1; bin=${2:-./rattlemix}
ref=/tmp/cmp-ref.xml; mine=/tmp/cmp-mine.xml
(cd "$dir" && npx --prefix ${REPOMIX_PREFIX:-$HOME/repomix-baseline} repomix --no-security-check --no-git-sort-by-changes --stdout . > $ref 2>/tmp/cmp-ref.err)
(cd "$dir" && "$bin" --stdout . > $mine)
if cmp -s $ref $mine; then echo "IDENTICAL $(wc -c < $ref) bytes"; else
  echo "DIFFER ref=$(wc -c < $ref) mine=$(wc -c < $mine)"
  grep -o '<file path="[^"]*"' $ref | sed 's/<file path="//;s/"$//' > /tmp/cmp-ref.files
  grep -o '<file path="[^"]*"' $mine | sed 's/<file path="//;s/"$//' > /tmp/cmp-mine.files
  echo "files ref=$(wc -l < /tmp/cmp-ref.files) mine=$(wc -l < /tmp/cmp-mine.files)"
  diff <(sort /tmp/cmp-ref.files) <(sort /tmp/cmp-mine.files) | head -20
  echo "--- order diff:"; diff /tmp/cmp-ref.files /tmp/cmp-mine.files | head -10
  echo "--- first byte diff:"; cmp $ref $mine | head -2
fi
