#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C

usage() {
    printf 'Usage: bash %s <wayland|x11> <taskbook-exe> <log-path> [expected-scale]\n' "$0" >&2
    exit 2
}

fail() {
    printf 'linux-window: %s\n' "$*" >&2
    exit 1
}

(( $# == 3 || $# == 4 )) || usage
backend=$1
exe=$2
log=$3
expected=${4-}
case "$backend" in
    wayland) setup_event=wayland.globals; other_event=x11.setup ;;
    x11) setup_event=x11.setup; other_event=wayland.globals ;;
    *) usage ;;
esac
if (( $# == 4 )); then
    [[ $expected =~ ^([0-9]+([.][0-9]+)?|[.][0-9]+)$ && $expected =~ [1-9] ]] || usage
fi
[[ -n $exe && -n $log ]] || usage
[[ $exe == */* ]] || exe=./$exe
[[ -f $exe && -x $exe ]] || fail "not an executable file: $exe"
stdio=$log.stdio.log
if [[ $log -ef $exe || $stdio -ef $exe || $log -ef $stdio ]]; then
    fail 'the executable and both logs must be distinct files'
fi
mkdir -p -- "$(dirname -- "$log")"
: > "$log"
: > "$stdio"

pid=
cleanup() {
    local status=$?
    if [[ -n $pid ]]; then
        kill -KILL "$pid" 2>/dev/null || :
        wait "$pid" 2>/dev/null || :
    fi
    if (( status != 0 )); then
        printf '\n--- %s ---\n' "$log" >&2
        cat -- "$log" >&2
        printf '\n--- %s ---\n' "$stdio" >&2
        cat -- "$stdio" >&2
    fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

proof() {
    awk -v backend="event=$setup_event" -v other="event=$other_event" -v expected="$expected" '
        $2 !~ /^t_ms=[0-9]+$/ || $3 != "app=kargui" { next }
        $4 == other { wrong_backend = 1 }
        $4 == backend { setup = $0 }
        setup && $4 == "event=window.shown" { shown = $0 }
        setup && expected != "" && ($4 == "event=window.shown" || $4 == "event=window.size") {
            if (match($0, / args="[^"]*"/)) {
                args = substr($0, RSTART + 7, RLENGTH - 8)
                if (args !~ /(^|[[:space:]])win=/ && match(args, /(^|[[:space:]])scale=[0-9]+([.][0-9]+)?([[:space:]]|$)/)) {
                    scale = substr(args, RSTART, RLENGTH)
                    sub(/^.*scale=/, "", scale)
                    if (scale + 0 == expected + 0) scale_line = $0
                }
            }
        }
        shown && $4 == "event=ready" { ready = $0 }
        ready && $4 == "event=bench.scroll.done" && match($0, / result="frames=[0-9]+([[:space:]][^"]*)?"$/) {
            result = substr($0, RSTART)
            sub(/^ result="frames=/, "", result)
            frames = result + 0
            done = $0
        }
        END {
            if (wrong_backend) exit 11
            if (done && frames <= 1) exit 12
            if (!done || (expected != "" && !scale_line)) exit 10
            print setup
            print shown
            if (scale_line && scale_line != shown) print scale_line
            print ready
            print done
        }
    ' < "$log"
}

# 完了しても窓は開いたままなので、この起動で得た PID だけを片づける。
KARGUI_BACKEND=$backend "$exe" --items 100 --bench-scroll 1 --no-focus --log "$log" > "$stdio" 2>&1 &
pid=$!
deadline=$((SECONDS + 30))
while (( SECONDS < deadline )); do
    if evidence=$(proof); then
        printf '%s\n' "$evidence"
        exit 0
    else
        case $? in
            10) ;; # まだ必要な記録がそろっていない。
            11) fail "unexpected backend event: $other_event (requested $backend)" ;;
            12) fail 'scroll benchmark presented fewer than two frames' ;;
            *) fail 'could not read taskbook evidence' ;;
        esac
    fi
    if [[ -z $(jobs -pr) ]]; then
        status=0
        wait "$pid" || status=$?
        pid=
        fail "taskbook exited (status $status) before proving $backend presentation${expected:+ at scale $expected}"
    fi
    sleep 0.2
done
fail "timed out waiting for $backend presentation and multiple scroll frames${expected:+ at scale $expected}"
