#!/bin/bash
# bench.sh name program.exe [runs] [seconds of rest] : the same as run.ps1 on the bench without Windows (Wine and the stand-in for the
# compositor, which Wine does not have). DISPLAY and WINEPREFIX say where. The results go to $OUT, or to the folder this is called from.
set -e
name=$1 exe=$(realpath "$2") runs=${3:-20} rest=${4:-60} out=${OUT:-$PWD} here=$(dirname "$(realpath "$0")")
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT
win() { echo "Z:$1" | tr / '\\'; }
go() {
    rm -rf "$home/data" && cp -r "$here/home" "$home/data"
    cd "${BENCH:-$here}" && env -i $MORE LC_ALL=C.UTF-8 HOME="$HOME" USER=ada PATH=/usr/bin:/bin DISPLAY="$DISPLAY" WINEPREFIX="$WINEPREFIX" WINEDEBUG=-all LIBGL_ALWAYS_SOFTWARE=1 \
        WINEDLLOVERRIDES="coremessaging,winsqlite3=n;wtsapi32=n,b;mscoree,mshtml=" SHEER_TEST=1 SHEER_HOME="$(win "$home/data")" \
        timeout "${LIMIT:-900}" "${WINE:-wine64}" "$exe" --measure "$@" 2> /dev/null
}
for part in ${PARTS:-start views rest}; do
    rm -f "$out/$name.$part.txt"
    case $part in
        start) for _ in $(seq "$runs"); do go start "$(win "$out/$name.start.txt")"; done ;;
        views | search | change) go "$part" "$(win "$out/$name.$part.txt")" "$runs" ;;
        rest)
            # Windows does not say how often a thread was woken up. Here the system does, for all threads together.
            go rest "$(win "$out/$name.rest.txt")" "$rest" &
            sleep 21
            pid=$(pgrep -f "^$(win "$exe" | sed 's/[\\.]/./g') --measure rest|^$exe --measure rest" | head -1)
            count() { cat /proc/"$pid"/task/*/status 2> /dev/null | awk '/^voluntary_ctxt/ { n += $2 } END { print n + 0 }'; }
            was=$(count); sleep $((rest - 5)); now=$(count)
            wait
            printf 'rest all threads woke per minute\t\t1\t%s\t%s\n' $(((now - was) * 60 / (rest - 5))) $(((now - was) * 60 / (rest - 5))) >> "$out/$name.rest.txt"
            ;;
    esac
done
