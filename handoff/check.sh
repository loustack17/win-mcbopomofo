#!/bin/bash
# handoff/check.sh rust|cpp|pipe   run the checks that work on Linux; setup.sh first
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
REPO=${REPO:-$(cd "$HERE/.." && pwd)}
W=${HANDOFF_WORK:-$HOME/mcb-tools}
export RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-stable}
GTEST=/usr/src/googletest/googletest

rust() {
  cd "$REPO/rust"
  cargo fmt --check
  cargo clippy --all-targets --locked -- -D warnings -W clippy::pedantic
  RUSTFLAGS="-C link-arg=$W/libicushim.a -C link-arg=-licui18n -C link-arg=-licuuc" \
    CARGO_TARGET_DIR="$W/test-target" cargo test --locked
}

cpp() {
  local server=$REPO/src/Server engine=$REPO/src/Server/Engine tools=$HERE/tools/cpp-tests out=$W/cpp
  (cd "$REPO/rust" && CARGO_TARGET_DIR="$W/target" cargo build --release --locked)
  rm -rf "$out"; mkdir -p "$out"; cd "$out"
  local include=(-I"$tools/shim" -iquote "$server" -I"$engine" -I"$REPO/src/Common" -I"$REPO/src/Client" -I"$server")
  local source
  for source in "$engine"/{McBopomofoLM,UTF8Helper,VariantAnnotator}.cpp "$tools/logstub.cpp"; do
    g++ -std=c++17 -w "${include[@]}" -c "$source" -o "$(basename "$source" .cpp).o"
  done
  ar rcs libengine.a ./*.o
  local libraries=("$out/libengine.a" "$W/target/release/libmcbopomofo_core.a" -ldl "$W/libicushim.a" -licuio -licui18n -licuuc)
  g++ -std=c++17 -w -o EngineTest "$engine"/{McBopomofoLMTest,UTF8HelperTest,VariantAnnotatorTest}.cpp "${include[@]}" "${libraries[@]}" -lgtest_main -lgtest -lpthread
  g++ -std=c++17 -w -o DictionaryDataTest "$REPO"/tests/{DictionaryDataTest,UserPhraseFilesTest}.cpp -DWINMCBOPOMOFO_DATA_DIR="\"$REPO/data\"" "${include[@]}" "${libraries[@]}" -lgtest_main -lgtest -lpthread
  g++ -std=c++20 -w -include "$tools/win.h" -o BugReproTest "$REPO/tests/BugReproTest.cpp" "$server"/{InputController,WindowsKeyBridge}.cpp "$tools"/{occ,dictstub}.cpp "${include[@]}" "${libraries[@]}" -lgtest -lpthread
  ./BugReproTest
  (cd "$REPO/data" && "$out/EngineTest")
  ./DictionaryDataTest
}

pipe() {
  local cxx=(x86_64-w64-mingw32-g++-posix -std=c++20 -static -O2 -Wall -Wextra -I"$REPO/src/Common" -I"$GTEST/include" -I"$GTEST")
  mkdir -p "$W/pipe"; cd "$W/pipe"
  "${cxx[@]}" -o PipeTest.exe "$REPO"/{tests/PipeTest,src/Common/NamedPipe}.cpp "$GTEST"/src/{gtest-all,gtest_main}.cc -ladvapi32
  env -i HOME="$W/wine" PATH=/usr/bin:/bin WINEPREFIX="$W/wine/prefix" WINEDEBUG=-all timeout 300 wine ./PipeTest.exe
}

case ${1:-} in
  rust|cpp|pipe) "$1" ;;
  *) echo "usage: $0 rust|cpp|pipe"; exit 2 ;;
esac
