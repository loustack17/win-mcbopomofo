#!/bin/bash
# ./run.sh selftest   old against old (equal) and against faulted copies (each detected)
# ./run.sh fixes      scenarios on old and old-fixed; old against old-fixed (only F1..F10 differ)
# ./run.sh all        old-fixed against new: must be identical; scenarios on new
# Env: FORK, LIB (prebuilt new library), ADAPTER (default src/adapter_new.cpp), SEEDS, EVENTS, JOBS, FIXFLAGS (-DMCB_F2_WITHIN_PAGE)
# Writes only under $HANDOFF_WORK. Run ../../setup.sh first.
set -uo pipefail
cd "$(dirname "$(readlink -f "$0")")"
G=$PWD
W=${HANDOFF_WORK:-$HOME/mcb-tools}
T=$W/old_tree
B=$W/compare-build
FORK=${FORK:-$(cd "$G/../../.." && pwd)}
ICU="$W/libicushim.a -licui18n -licuuc"
JOBS=${JOBS:-$(nproc)}
mkdir -p $B

# build OUT tree lib adapter [flags]
build() {
  local out=$1 tree=$2 lib=$3 adapter=$4; shift 4
  local S=$tree/src/Server E=$tree/src/Server/Engine obj=$B/obj_$out
  rm -rf $obj; mkdir -p $obj
  local inc=(-I$G/shim -iquote $S -I$S -I$G/src -I$E -I$tree/src/Common)
  local f pids=() failed=0
  # every Server source except the Windows-only ones, so new files are picked up
  for f in $E/*.cpp $S/*.cpp $adapter $G/src/driver.cpp $G/src/stubs.cpp; do
    case $(basename $f) in
      *Test.cpp|main.cpp|CandidateWindow*.cpp|TooltipWindow.cpp|Settings*.cpp|Log.cpp|LanguageModelLoader.cpp|TimestampedPath.cpp) continue ;;
    esac
    while (( $(jobs -rp | wc -l) >= JOBS )); do wait -n; done
    g++ -O1 -std=c++17 -w "${inc[@]}" "$@" -c $f -o $obj/$(basename $f .cpp).o || touch $obj/failed &
  done
  wait
  [[ ! -e $obj/failed ]] || { echo "compile failed: $out"; return 1; }
  g++ $obj/*.o "$lib" $ICU -licuio -lpthread -ldl -o $B/$out
}

build_old() { build old $T $W/libold_core.a $G/src/adapter_old.cpp; }
build_fixed() {
  python3 -I fix.py $T $B/fixed_tree || return 1
  diff -ru $T/src $B/fixed_tree/src > $B/fixes.diff
  build fixed $B/fixed_tree $W/libold_core.a $G/src/adapter_old.cpp ${FIXFLAGS:-}
}

# compare LABEL oldBinary newBinary seeds events [marks | fixedBinary that writes the marks]: in chunks, equal traces are deleted
compare() {
  local label=$1 a=$2 b=$3 seeds=$4 events=$5 usemarks=${6:-} d=$B/run_$1
  rm -rf $d; mkdir -p $d
  local chunk=$(( 200000 / events )); (( chunk > 0 )) || chunk=1
  local first=1 i=0
  while (( first <= seeds )); do
    local n=$chunk; (( first + n - 1 > seeds )) && n=$(( seeds - first + 1 ))
    while (( $(jobs -rp | wc -l) >= (JOBS + 1) / 2 )); do wait -n; done
    (
      $a random $T/data $G/src/strokes.tsv $first $n $events $d/$i.oldmarks > $d/$i.old 2> $d/$i.oldstats & pa=$!
      $b random $T/data $G/src/strokes.tsv $first $n $events $d/$i.marks > $d/$i.new 2> $d/$i.newstats; rb=$?
      wait $pa; ra=$?
      if [[ -n $usemarks && $usemarks != marks ]]; then
        $usemarks random $T/data $G/src/strokes.tsv $first $n $events $d/$i.marks > /dev/null 2>&1 || echo "  chunk $i: marks run failed" > $d/$i.crash
      fi
      (( ra == 0 )) || echo "  chunk $i: first binary exit $ra: $(tail -3 $d/$i.oldstats)" > $d/$i.crash
      (( rb == 0 )) || echo "  chunk $i: second binary exit $rb: $(tail -3 $d/$i.newstats)" >> $d/$i.crash
      if (( ra == 0 && rb == 0 )) && [[ -z $usemarks ]] && cmp -s $d/$i.old $d/$i.new; then
        echo "$label: events=$(grep -c '^[0-9]' $d/$i.old) sequences=$n unexplained=0" > $d/$i.result
      else
        python3 -I compare.py "$label" $d/$i.old $d/$i.new ${usemarks:+$d/$i.marks} > $d/$i.result || touch $d/$i.differs
      fi
      rm -f $d/$i.old $d/$i.new
    ) &
    first=$(( first + n )); i=$(( i + 1 ))
  done
  wait
  cat $d/*.crash 2>/dev/null | head
  awk -v label=$label '/: events=/ { match($0, /events=[0-9]+/); e += substr($0, RSTART+7, RLENGTH-7); match($0, /sequences=[0-9]+/); s += substr($0, RSTART+10, RLENGTH-10); match($0, /unexplained=[0-9]+/); u += substr($0, RSTART+12, RLENGTH-12) }
       /^explained / { x[$2] += $3 }
       END { printf "%s: events=%d sequences=%d differing-unexplained-sequences=%d\n", label, e, s, u; for (k in x) printf "  first differences explained by %s: %d\n", k, x[k] }' $d/*.result
  if compgen -G "$d/*.differs" >/dev/null || compgen -G "$d/*.crash" >/dev/null; then
    cat $d/*.result | grep -v ': events=\|^explained' | head -400 | cut -c1-400
    return 1
  fi
}

# counters of the first binary; fails when a required one is 0
counts() {
  local d=$B/run_$1
  cat $d/*.oldstats | awk '/^count / { n[$2] += $3 } END { for (k in n) printf "%s %d\n", k, n[k] }' | sort > $d/counts.txt
  cat $d/*.oldstats | awk '/^first / && !seen[$2]++' > $d/first.txt
  echo "== coverage and suspicious-behaviour counters ($d/counts.txt)"
  column -c 160 $d/counts.txt
  [[ -s $d/first.txt ]] && { echo "== first sighting of each suspicious behaviour"; cut -c1-260 $d/first.txt; }
  local zero=$(awk '$2 == 0 && $1 !~ /^odd:/' $d/counts.txt)
  if [[ -n $zero ]]; then echo "NEVER REACHED:"; echo "$zero"; return 1; fi
  echo "every required counter is above 0"
}

status=0
case ${1:-all} in
  selftest)
    build_old || exit 1
    cp $B/old $B/same
    echo "== old vs old"; compare same $B/old $B/same ${SEEDS:-2048} ${EVENTS:-500} || status=1
    counts same || status=1
    for fault in tab page highlight beep cancel consumed marking usage; do
      python3 -I fault.py $fault $T $B/fault_$fault || exit 1
      build f_$fault $B/fault_$fault $W/libold_core.a $G/src/adapter_old.cpp || exit 1
      echo "== fault $fault (must differ)"
      if compare f_$fault $B/old $B/f_$fault ${FSEEDS:-200} 500 > $B/fault_$fault.log; then
        echo "fault $fault NOT detected"; status=1
      else head -1 $B/fault_$fault.log; echo "detected"; fi
    done ;;
  fixes)
    build_old || exit 1
    build_fixed || exit 1
    echo "== scenarios, old (every F line should FAIL; F1i and F10b keep the behaviour of today)"; $B/old scenarios $T/data > $B/scenarios_old.txt; cat $B/scenarios_old.txt
    echo "== scenarios, old-fixed (all must PASS)"; $B/fixed scenarios $T/data > $B/scenarios_fixed.txt || status=1; cat $B/scenarios_fixed.txt
    echo "== old vs old-fixed, short sequences"; compare fixes $B/old $B/fixed ${SEEDS:-6000} ${EVENTS:-80} marks || status=1 ;;
  all)
    build_old || exit 1
    build_fixed || exit 1
    rm -rf $B/new_tree; mkdir -p $B/new_tree; cp -r $FORK/src $FORK/rust $B/new_tree/ 2>/dev/null; rm -rf $B/new_tree/rust/target
    if [[ -z ${LIB:-} ]]; then
      (cd $B/new_tree/rust && RUSTFLAGS= RUSTUP_TOOLCHAIN=stable CARGO_TARGET_DIR=$B/target cargo build --release --locked) || exit 1
      LIB=$B/target/release/libmcbopomofo_core.a
    fi
    build new $B/new_tree "$LIB" ${ADAPTER:-$G/src/adapter_new.cpp} || exit 1
    echo "== scenarios, new (all must PASS)"; $B/new scenarios $T/data > $B/scenarios_new.txt || status=1; cat $B/scenarios_new.txt
    echo "== scenario output, old-fixed vs new"; diff $B/scenarios_fixed.txt $B/scenarios_new.txt && echo identical || status=1
    echo "== old-fixed vs new, long sequences"; compare all $B/fixed $B/new ${SEEDS:-2048} ${EVENTS:-500} || status=1
    counts all || status=1
    echo "== old-fixed vs new, short sequences"; compare short $B/fixed $B/new 6000 80 || status=1
    echo "== old vs new, short sequences (each first difference must be a listed fix)"; compare oldnew $B/old $B/new 6000 80 $B/fixed || status=1
    echo "== old vs new, long sequences"; compare oldnewlong $B/old $B/new ${SEEDS:-2048} ${EVENTS:-500} $B/fixed || status=1
    echo "== fix paths reached on the old-fixed side"; grep '^fix-path' $B/run_all/counts.txt
    [[ $(grep -c '^fix-path' $B/run_all/counts.txt) == 11 ]] || { echo "a fix path was never reached"; status=1; }
    echo "== old-fixed vs new, very long sequences (override model and usage file fill up)"; compare long $B/fixed $B/new 32 20000 || status=1 ;;
  *) echo "usage: run.sh selftest|fixes|all"; exit 2 ;;
esac
echo "exit=$status"
exit $status
