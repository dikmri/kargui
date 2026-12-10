#!/usr/bin/env bash
# macos-window の成果物から、実際の AX 操作と別窓の開閉を確かめる。
# 日本語入力は仮想ランナーの入力ソースに左右されるため、観測できなければ未確認とする。
set -euo pipefail

if [[ $# != 1 || ! -d $1 ]]; then
    echo 'Usage: bash tools/ci/check-macos-window.sh <artifact-directory>' >&2
    exit 2
fi
shots=$1

require_event() {
    local file=$1 pattern=$2 description=$3
    if ! grep -Eq -- "$pattern" "$shots/$file"; then
        printf 'FAIL %s (%s)\n' "$description" "$file" >&2
        exit 1
    fi
}

require_event input-a11y.log ' event=a11y\.activate ' 'AccessKit activation'
for file in input-a11y-drive.txt input-a11y.log; do
    case $file in
        *-drive.txt) pattern='step axpress:.* press=0$' ;;
        *) pattern=' event=a11y\.action args="action=Click .*" result="queued"$' ;;
    esac
    count=$(grep -Ec -- "$pattern" "$shots/$file" || true)
    if [[ $count != 2 ]]; then
        printf 'FAIL expected two successful AX presses, got %s (%s)\n' "$count" "$file" >&2
        exit 1
    fi
done
if [[ ! -s $shots/input-a11y.png ]]; then
    echo 'FAIL the AX test did not save its rendered result.' >&2
    exit 1
fi
require_event input-windows.log ' event=window\.shown args="[^"]+ win=props"' 'secondary window presented'
require_event input-windows.log ' event=window\.closed_by_user args="key=props" result="open=false"' 'secondary window closed'

scales=$(sed -nE 's/.* event=window\.shown args="physical=[0-9]+x[0-9]+ scale=([0-9.]+)([ "].*)/\1/p' \
    "$shots/input-a11y.log" "$shots/input-windows.log" | sort -u | paste -sd ',' -)
if [[ -z $scales ]]; then
    echo 'FAIL no observed backing scale in the window logs.' >&2
    exit 1
fi
printf 'PASS native AX requests and secondary window lifecycle; backing scales: %s\n' "$scales"

ime=0
for file in "$shots/input-ime.log" "$shots/input-ime-2.log"; do
    if [[ -f $file ]] && awk '/ event=ime\.preedit / { preedit = 1 } preedit && / event=ime\.commit / { commit = 1; exit } END { exit !commit }' "$file"; then
        ime=$((ime + 1))
    fi
done
if [[ $ime == 0 ]]; then
    echo 'NOT OBSERVED: native IME preedit followed by commit (inspect the IME artifacts).'
else
    printf 'OBSERVED native IME preedit followed by commit in %s run(s).\n' "$ime"
fi
