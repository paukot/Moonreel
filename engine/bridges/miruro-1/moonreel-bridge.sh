#!/bin/sh
# moonreel-bridge: protocol 1, for ani-cli 5.2.x (provider: miruro)
# SPDX-License-Identifier: GPL-3.0-or-later
# Usage: sh moonreel-bridge.sh <ani-cli> <selftest|search|episodes|links> [args]
# shellcheck disable=SC2034,SC2154  # curl_exe, anime_id and links are shared with the script

script="$1"
op="$2"
[ -r "$script" ] && [ -n "$op" ] || exit 64
shift 2
tab="$(printf '\t')"

for prog in sed grep cut tr sort head; do
    command -v "$prog" >/dev/null 2>&1 || { printf 'missing: %s\n' "$prog" >&2; exit 69; }
done

# Load everything above the MAIN marker: version_number and the functions.
grep -q '^# MAIN$' "$script" || exit 70
eval "$(sed '/^# MAIN$/,$d' "$script")" || exit 70

# The scraping functions read these from the main section.
eval "$(sed -n '/^# MAIN$/,$p' "$script" | grep -E '^(miruro_base|agent)=' | head -n 2)"
[ -n "${miruro_base:-}" ] && [ -n "${agent:-}" ] || exit 70
for fn in miruro_search miruro_episodes miruro_media dep_ch_failover; do
    command -v "$fn" >/dev/null 2>&1 || exit 70
done
# The candidate list is the script's own, so a pack with new names needs no new bridge.
# shellcheck disable=SC2016  # the pattern matches a literal $(
curl_list="$(sed -n '/^# MAIN$/,$p' "$script" |
    sed -n 's/^curl_exe=\$(dep_ch_failover "\([^"]*\)").*/\1/p' | head -n 1)"
[ -n "$curl_list" ] || exit 70
curl_exe="$(dep_ch_failover "$curl_list")" ||
    { printf 'missing: curl\n' >&2; exit 69; }

printf 'MRB\t1\t%s\t%s\n' "$op" "${version_number:-unknown}"
count=0

case "$op" in
    selftest)
        printf 'OK\tmiruro\tlinks\n'
        printf 'UA\t%s\n' "$agent"
        count=2
        ;;
    search)
        [ $# -eq 2 ] || exit 64                        # $2 (mode) is unused by this provider
        query="$(printf '%s' "$1" | sed 's| |+|g')"   # same transformation the main section applies
        out="$(miruro_search "$query")" || exit 1
        while IFS= read -r line || [ -n "$line" ]; do
            case "$line" in *:*"$tab"*) ;; *) continue ;; esac  # not a result, e.g. info output
            token="${line%%"$tab"*}"
            title="$(printf '%s' "${line#*"$tab"}" | tr '\t\r' '  ')"
            al="${token%%:*}"
            mal="${token##*:}"
            printf 'R\t%s\t%s\t%s\t%s\n' "$token" "$al" "$mal" "$title"
            count=$((count + 1))
        done <<EOF
$out
EOF
        ;;
    episodes)
        [ $# -eq 2 ] || exit 64                        # $2 (mode) is unused by this provider
        out="$(miruro_episodes "$1")" || exit 1
        while IFS= read -r ep || [ -n "$ep" ]; do
            case "$ep" in '' | *[!0-9.]*) continue ;; esac      # not a number, e.g. info output
            printf 'E\t%s\n' "$ep"
            count=$((count + 1))
        done <<EOF
$out
EOF
        ;;
    links)
        [ $# -eq 3 ] || exit 64
        anime_id="$1"
        miruro_media "$2" "$3" || exit 3               # also after a failed request: see "Exit codes"
        while IFS= read -r line || [ -n "$line" ]; do
            [ -n "$line" ] || continue
            head_part="${line%%>*}"             # "<quality> <server> "
            rest="${line#*>}"                   # "<url>|<referer>|<origin>|<hls>|<audio>|<subs>"
            quality="${head_part%% *}"
            server="${head_part#* }"
            server="${server% }"
            # Split from the right, so that a "|" in the stream URL stays in it.
            subs="${rest##*|}"
            rest="${rest%|*}"
            audio="${rest##*|}"
            rest="${rest%|*}"
            hls="${rest##*|}"
            rest="${rest%|*}"
            origin="${rest##*|}"
            rest="${rest%|*}"
            refr="${rest##*|}"
            url="${rest%|*}"
            printf 'L\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
                "$quality" "$server" "$url" "$refr" "$origin" "${hls:-0}" "$audio" "$subs"
            count=$((count + 1))
        done <<EOF
$links
EOF
        ;;
    *) exit 64 ;;
esac

printf 'END\t%s\n' "$count"
