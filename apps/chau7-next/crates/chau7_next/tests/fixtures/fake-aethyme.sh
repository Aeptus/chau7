#!/bin/sh
# Each caller supplies a private working directory. Never rewrite a script
# that another thread may be launching.
set -eu
[ "$GH_PROMPT_DISABLED:$GIT_TERMINAL_PROMPT:$NO_COLOR" = '1:0:1' ] || exit 91
if [ -e unsupported ]; then
    printf 'schema upgrade required' >&2
    exit 2
fi
printf '%s\n' "$*" >> calls
case "$3:$4:$5" in
    watch:pr:list)
        if [ -e overflow-list ]; then
            printf '%s\n' attempt >> attempts
            exec head -c 4194305 /dev/zero
        fi
        cat watches.json ;;
    watch:pr:poll) printf '{}' ;;
    deliveries:claim:--adapter)
        if [ -e overflow-claim ]; then
            printf '%s\n' attempt >> attempts
            exec head -c 4194305 /dev/zero
        elif [ -e claimed ]; then
            cat empty.json
        else
            touch claimed
            cat claim.json
        fi ;;
    deliveries:complete:--id)
        if [ ! -e ack-confirmed ]; then
            if [ -e overflow-ack ]; then exec head -c 4194305 /dev/zero; fi
            if [ -e fail-ack ]; then exit 3; fi
        fi
        printf '{}' ;;
    *) exit 92 ;;
esac
