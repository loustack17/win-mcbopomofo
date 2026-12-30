#!/bin/bash
# Prepares the Linux checks for this repository. Run once per machine, as root.
# Everything it builds goes to $HANDOFF_WORK (default ~/mcb-tools), outside the repository.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$HERE/.." && pwd)
W=${HANDOFF_WORK:-$HOME/mcb-tools}
OLD_ENGINE=e4f8b2f  # last commit with the C++ key handling, the reference for comparisons
mkdir -p "$W/wine"

if ! dpkg -s libicu-dev libgtest-dev g++-mingw-w64-x86-64-posix wine64 >/dev/null 2>&1; then
  apt-get update
  apt-get install -y libicu-dev libgtest-dev googletest g++-mingw-w64-x86-64-posix wine64
fi

icu_version=$(echo U_ICU_VERSION_MAJOR_NUM | gcc -E -P -include unicode/uvernum.h - | tail -1)
gcc -c -DICU_VERSION="$icu_version" "$HERE/tools/icu/icu_dates.S" -o "$W/icu_dates.o"
gcc -O2 -c "$HERE/tools/icu/icu_transliteration.c" -o "$W/icu_transliteration.o"
rm -f "$W/libicushim.a"
ar rcs "$W/libicushim.a" "$W"/icu_*.o

git -C "$REPO" cat-file -e "$OLD_ENGINE^{commit}" 2>/dev/null || git -C "$REPO" fetch origin rust --unshallow
rm -rf "$W/old_tree" && mkdir -p "$W/old_tree"
git -C "$REPO" archive "$OLD_ENGINE" | tar x -C "$W/old_tree"
(cd "$W/old_tree/rust" && RUSTFLAGS= RUSTUP_TOOLCHAIN=stable CARGO_TARGET_DIR="$W/old-target" cargo build --release --locked)
cp "$W/old-target/release/libmcbopomofo_core.a" "$W/libold_core.a"
echo "ready: $W"
