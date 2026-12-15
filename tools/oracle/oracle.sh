#!/usr/bin/env bash
# Builds and runs the C++ oracle of paperust-hyphen from papyrix-reader, in the oracle container:
# `just oracle [command]`.
#
#   oracle.sh hyphen   export the hyphenation tries to assets/ and the C++ break points of
#                      testdata/hyphen/words.txt to testdata/golden/hyphen/breaks.txt
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
CPP="${PAPYRIX_CPP:-$ROOT/../papyrix-reader}"
BUILD="$ROOT/target/oracle"
JOBS="$(getconf _NPROCESSORS_ONLN)"

[ -f "$CPP/platformio.ini" ] || { echo "papyrix-reader not found at $CPP (set PAPYRIX_CPP)" >&2; exit 1; }

case "${1:-}" in
  hyphen)
    mkdir -p "$BUILD/hyphen" "$ROOT/assets" "$ROOT/testdata/golden/hyphen"
    H="$CPP/lib/Hyphenation/src"
    g++ -std=c++20 -O1 -I"$H" -I"$CPP/lib/Utf8/src" "$ROOT/tools/oracle/hyphen/main.cpp" "$H/Hyphenation.cpp" \
      "$H/Hyphenator.cpp" "$H/HyphenationCommon.cpp" "$H/LiangHyphenation.cpp" "$H/LanguageRegistry.cpp" \
      "$CPP/lib/Utf8/src/Utf8.cpp" -o "$BUILD/hyphen/hyphen_oracle"
    "$BUILD/hyphen/hyphen_oracle" tries "$ROOT/assets"
    "$BUILD/hyphen/hyphen_oracle" breaks "$ROOT/testdata/hyphen/words.txt" > "$ROOT/testdata/golden/hyphen/breaks.txt"
    echo "breaks.txt: $(wc -l < "$ROOT/testdata/golden/hyphen/breaks.txt") lines"
    ;;
  *)
    awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "${BASH_SOURCE[0]}"
    exit 2
    ;;
esac
