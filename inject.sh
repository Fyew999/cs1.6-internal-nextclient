#!/bin/sh
D=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
L="$D/lancet"
[ -x "$L" ] || exit 1

if "$L" --list --native | grep -Eq '(^|[[:space:]])hl_linux([[:space:]]|$)'; then
    exec "$L" -p hl_linux -d "$D/dist/libsimona_cs16.so"
fi
if "$L" --list | grep -Eq '(^|[[:space:]])hl[.]exe([[:space:]]|$)'; then
    exec "$L" -p hl.exe -d "$D/dist/simona_cs16.dll"
fi
exit 1
