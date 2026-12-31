#!/usr/bin/env bash
# why.sh tests.txt: what went wrong in these tests, said where everybody can read it. The log is only for those who have an account at GitHub.
[ -s "$1" ] || exit 0
why=$(
  grep -E '^test .+FAILED' "$1"
  # Some only take long. Others never come to an end, and are stopped when the time is over.
  grep -oE '^test .+ has been running for over' "$1" | sed 's/^test //; s/ has been running for over$//' | while read -r name; do
    grep -qF "test $name ... " "$1" || echo "$name has not ended"
  done
  grep -A3 -E 'panicked at|^error' "$1" | head -80
  echo 'The last lines:'
  tail -n 4 "$1"
)
why=${why//'%'/%25} why=${why//$'\r'/}
echo "::error title=Tests::${why//$'\n'/%0A}"
