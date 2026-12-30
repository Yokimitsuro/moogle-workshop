#!/usr/bin/env bash
# A Mac has only the libraries of the system: the application must not need any other.
set -euo pipefail

program="$1"
libraries="$(otool -L "$program" | tail -n +2)"
echo "$libraries"
if grep -vE '^[[:space:]]+(/usr/lib/|/System/Library/)' <<< "$libraries"; then
  echo "::error::The application needs libraries that a Mac does not have."
  exit 1
fi
