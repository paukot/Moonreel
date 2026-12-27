# 4. The engine: integrating ani-cli

This is the contract between Moonreel and ani-cli. It is written against ani-cli **5.2.4**
(provider key `miruro`), read at source on 2026-12-25. The verified facts it relies on are in
[appendix A](appendix-a-ani-cli-reference.md). On 2026-12-26 both modes ran on Linux with
the real script: against a made-up site, and in one recorded run, with one show, against the
real source ([S1](appendix-b-open-spikes.md#s1-bridge-loading),
[S2](appendix-b-open-spikes.md#s2-fallback-mode-stand-in),
[S22](appendix-b-open-spikes.md#s22-fallback-mode-facts)). "The live run" below means that
one. Neither mode has run on macOS or Windows.

## Ground rules

1. Moonreel uses ani-cli for exactly three operations: **search**, **episode list**,
   **resolve stream links**. Nothing else ([G1](17-decisions.md)).
2. The upstream script is never modified. It is stored byte for byte and identified by
   its SHA-256.
3. ani-cli has **no stable machine interface**. Upstream declined one (issue #1605,
   closed as not planned in February 2026). Everything below depends on behaviour that
   can change in any release, so every dependency is listed, version-pinned and tested.
4. There are two ways to run an operation, tried in this order:
   - **Bridge mode**: Moonreel's bridge file loads the script's functions and calls them.
     Fast: one page load per operation, plus one small playlist per HLS stream when
     resolving. Results carry AniList and MAL IDs.
   - **Fallback mode**: Moonreel runs the whole script from outside, using its flags and
     hooks. Slow, titles only, but it depends on far less.

## Vocabulary

| Term | Meaning |
|---|---|
| **Engine** | The `crates/engine` module plus whatever it runs. |
| **Engine pack** | A folder holding one upstream script, the bridge that matches it, and `pack.json`. |
| **Bridge** | `moonreel-bridge.sh`, a POSIX shell file owned by Moonreel. |
| **Provider** | The site the script currently scrapes (`miruro` in 5.2.4). A provider switch upstream invalidates every stored source reference. |
| **Source ref** | The value the engine needs to address one show (see [03](03-architecture.md#core-types-cratescommon)). |
| **Runtime** | The POSIX shell and text tools the script runs in. |
| **Scratch folder** | A private folder under the cache directory, `moonreel-scratch`, used as ani-cli's history folder and for capture files. Cleared at startup. |

## The engine pack

```
<data>/engine/packs/<pack_id>/
  ani-cli                 upstream script, exact bytes
  moonreel-bridge.sh      bridge for this script (absent in untested packs)
  pack.json
```

`pack.json`:

```json
{
  "id": "5.2.4-miruro-1",
  "ani_cli_version": "5.2.4",
  "ani_cli_commit": "<40-hex upstream commit>",
  "ani_cli_sha256": "<hex>",
  "provider": "miruro",
  "bridge_protocol": 1,
  "bridge_sha256": "<hex>",
  "mode_scope": "links",
  "min_app_version": "0.1.0",
  "origin": "signed",
  "installed_at": "2026-12-25T18:00:00Z"
}
```

- `id` is `<ani-cli version>-<provider>-<bridge revision>`. Untested packs use
  `untested-<first 12 hex of the script's SHA-256>`.
- `origin` is `bundled` (shipped inside the installer), `signed` (downloaded from the
  manifest) or `untested` (fetched by the user through the escape hatch).
- `mode_scope` says where the sub/dub choice matters for this provider: `links` (only
  when resolving, as in 5.2.4, where search results and episode lists are the same for
  sub and dub) or `all` (search and episode lists differ per mode, as with an earlier
  provider). It comes from the manifest and is confirmed by the bridge's self-test. A
  pack that does not say (untested packs) is treated as `all`, which is always correct
  and only costs extra requests.
- Before every use the engine re-hashes both files and refuses a pack whose hashes do not
  match `pack.json` and, for `bundled` and `signed` packs, the signed manifest or the
  build-time list. This is cheap (two small files) and catches damaged and carelessly edited
  files. It is no protection against another program of the same user
  ([12](12-updates.md#verification)).
- An `untested` pack has no list that vouches for it, and its own `pack.json` is not enough:
  it runs only when the database holds the SHA-256 of its script as one the user accepted
  ([12](12-updates.md#the-escape-hatch)).

How packs are listed, signed, downloaded and selected: [12-updates.md](12-updates.md).

### Which pack and mode is used

```
active pack = the pack pinned in Settings → Engine, if there is one; otherwise the pack
              chosen by the update rules (12-updates.md, "Choosing a pack"): normally the
              newest one that is `current` in the signed list, once it has passed its
              self-test
mode        = Bridge    if the pack has a bridge AND its selftest passed
              Fallback  otherwise (untested packs, or a bridge that reports a mismatch)
```

The mode is decided at each start, when a pack becomes active, and whenever a bridge
operation exits with code 70 (mismatch). It is shown in Settings → Engine and in the
diagnostics bundle.

- A start runs only the bridge's `selftest`, which needs no network. A mismatch is
  remembered with the pack (`fallback_only`), also over a restart, for as long as both files
  keep their checksums. That includes a mismatch that an operation finds while the start is
  still testing. With other files the `selftest` decides again.
- A `selftest` that fails for another reason, such as a missing program or a slow machine,
  says nothing about the pack: it stays in bridge mode, and the next operation reports the
  problem.
- When the `selftest` names another `mode_scope` than `pack.json`, `all` is used.
- The app waits for this `selftest` before it opens its window, so one that hangs delays the
  start by the whole 5 s of its [time limit](#timeouts-and-limits).
- When the active pack cannot be used, the engine takes the
  [bundled one](12-updates.md#the-bundled-pack).

Fallback mode shows a small persistent notice on search results: "Limited mode: matching
may be less accurate."

## Runtime and environment

### What the script needs

| Mode | Programs |
|---|---|
| Both | `sh`, `sed`, `grep`, `cut`, `tr`, `sort`, `head`, and `curl` or a curl-impersonate binary |
| Fallback mode also | `tail`, `wc`, `nl`, `cat`, `mkdir`, `mv`, `uname`, and a menu program (the [stand-in](#the-menu-stand-in)) |

The bridge checks the first row itself and exits 69 when one is missing. `rm` is used only
when a run is interrupted, and `tput` may be missing: each call then leaves a harmless
"not found" line on standard error. Neither mode needs a player, fzf, patch, yt-dlp or
ffmpeg.

| OS | Runtime |
|---|---|
| Linux, BSD | `/bin/sh` and the system's text tools |
| macOS | `/bin/sh` and the system's BSD text tools (upstream supports this as tier 1) |
| Windows | `sh.exe` from Git for Windows (found or downloaded, [G10](17-decisions.md)) and its bundled tools; `curl.exe` from Git for Windows, else the one in `System32` |

On Alpine-based systems upstream's own instructions install GNU `grep` and `sed`. The
BusyBox versions (1.36 and 1.38) gave the same results on the made-up pages of S1 and S2,
and 1.36 also on the pages of the live run. Moonreel does not use BusyBox for Windows as its
runtime unless a spike proves it works ([S3](appendix-b-open-spikes.md#s3-windows-shell-runtime)).

### Environment

Every engine subprocess starts with a cleared environment and exactly these variables:

| Variable | Value | Why |
|---|---|---|
| `PATH` | The `menu` folder of the run's own folder (fallback mode only) : the folder of curl-impersonate, if Moonreel's own copy or one chosen by hand is in use : `<runtime bin dir>` : the user's `PATH`, without empty entries, which would mean the working directory | The script picks the first curl-impersonate name it finds, then `curl` |
| `CURL_CA_BUNDLE` | Only with such a curl-impersonate, and only where `/etc/ssl/certs/ca-certificates.crt` is missing: `/etc/ssl/ca-bundle.pem` (openSUSE) or `/etc/pki/tls/certs/ca-bundle.crt` (Fedora) | It was built to look for the certificates in the first place |
| `HOME` | The user's home | curl and the shell expect it |
| `TMPDIR` | The scratch folder; in fallback mode the run's own folder in it | Keeps stray temp files inside Moonreel's cache |
| `TEMP` | The user's value, or the scratch folder if unset | Git for Windows takes the `TEMP` of the first running shell as the `/tmp` of every shell of the user. A folder that is removed after the run would take `/tmp` away from the others, the user's own Git Bash included |
| `LANG` | The user's value, or `C.UTF-8` if unset | Titles are UTF-8 |
| `TERM` | `dumb` | Quiets `tput` |
| `ANI_CLI_HIST_DIR` | The same folder | The user's real history is never touched; fallback mode reads this file |
| `ANI_CLI_PLAYER` | `debug` (fallback mode only) | Prints links, never starts a player |
| `ANI_CLI_MODE`, `ANI_CLI_QUALITY`, `ANI_CLI_EXACT` | Unset | A user's shell profile must not change behaviour. Moonreel passes `--dub` itself, chooses the quality itself ([below](#choosing-a-link)) and applies the exact-match filter itself ([below](#exact-match)) |
| `MOONREEL_CAPTURE` | Path of the capture file (fallback mode only) | Read by the menu stand-in |
| Proxy variables (`http_proxy`, `https_proxy`, `all_proxy`, `no_proxy`, both cases) | Passed through if set. When the setting `network.proxy` has a value, `all_proxy` with that value replaces them all | Users behind a proxy. curl prefers `http_proxy` and `https_proxy` to `all_proxy`, so passing both would undo the setting |

Working directory: the same folder. Standard input: closed (`/dev/null`).

Each fallback run gets a folder of its own inside the scratch folder, for its history file,
its capture file and its temporary files. Two resolves may run at once, and a shared history
file would give one the ID of the other. The folder is removed when the run has ended.

### Timeouts and limits

| Operation | Timeout | Concurrency |
|---|---|---|
| search | 20 s (bridge), 30 s (fallback) | 1 |
| episodes | 20 s (bridge), 40 s (fallback) | 2 |
| resolve | 45 s (bridge), 75 s (fallback) | 2 |
| selftest | 5 s | 1 |

On timeout the whole process group is killed and the operation fails with
`engine.timeout`. A minimum of 1 second separates process starts. Both modes share one set of
limits. A newer search cancels an older one still running, which then ends with
`engine.cancelled`; that is not a failure and is never shown. A search the user did not type
(finding a show again, the self-test) waits its turn: it cancels no other search and no other
search cancels it. More than 2 MB on standard output and standard error together
aborts the operation (`engine.parse_failed`).

The script gives each request 10 seconds and sends them one after another. A resolve asks
for the page and then for one playlist per HLS stream: 8 or 9 requests in bridge mode and 10
or 11 in fallback mode in the live run, where one playlist per resolve ran into the 10
seconds. The resolve timeouts leave room for about three playlists that hang. With more, the
operation ends with `engine.timeout` even if other streams had answered.

## Bridge mode

### How the bridge loads the script

In 5.2.4 everything above the line `# MAIN` is a version assignment and function
definitions; everything below is the interactive program. The bridge evaluates the part
above the marker, then sets the three variables the scraping functions read from the main
section. `miruro_base` and `agent` are plain assignments, so their lines are extracted
and evaluated. `curl_exe` is a command substitution that ends in `die`, so its line is
not evaluated: the bridge reads only the candidate list out of it and calls the script's
own `dep_ch_failover` with that list.

The bridge is therefore tied to: the marker line, the names and calling conventions of
`miruro_search`, `miruro_episodes`, `miruro_media` and `dep_ch_failover`, the `links`
output variable and its line format, and those three assignments. All of these are
checked by `selftest`; if any is missing the bridge exits with code 70 and Moonreel
switches the pack to fallback mode.

### Command line

```
sh moonreel-bridge.sh <path to ani-cli> <operation> [arguments…]
```

| Operation | Arguments | Calls |
|---|---|---|
| `selftest` | none | Nothing on the network; checks the script's structure |
| `search` | `<query> <sub\|dub>` | `miruro_search` |
| `episodes` | `<token> <sub\|dub>` | `miruro_episodes` |
| `links` | `<token> <episode> <sub\|dub>` | `miruro_media` |

Every operation that could depend on the mode takes it, so the command line does not
change when a provider needs it. The 5.2.4 bridge ignores the mode for `search` and
`episodes`, because that script's search and episode list are the same for sub and dub
(its `mode_scope` is `links`).

A query of nothing but spaces gives an empty result, and nothing is run.

`<token>` is the first field of a search result, passed back unchanged. In 5.2.4 it has
the form `<AniList id>:<site id>:<MAL id>`, but Moonreel treats it as opaque apart from
what the bridge prints.

### Output protocol (bridge protocol 1)

Standard output is UTF-8 lines of tab-separated fields. The first line is a header, the
last line a trailer. Anything upstream prints with `info` goes to standard output too, so
Moonreel ignores every line that does not start with a known record tag.

```
MRB<TAB>1<TAB><operation><TAB><ani-cli version>
…records…
END<TAB><record count>
```

| Operation | Record |
|---|---|
| `selftest` | `OK<TAB><provider><TAB><mode scope: links\|all>`, then `UA<TAB><the script's user agent>` |
| `search` | `R<TAB><token><TAB><AniList id><TAB><MAL id><TAB><title>` |
| `episodes` | `E<TAB><episode number>` |
| `links` | `L<TAB><quality><TAB><server><TAB><url><TAB><referer><TAB><origin><TAB><hls 0\|1><TAB><audio url><TAB><subtitle url>` |

Rules:

- Empty fields are empty strings between tabs. A missing MAL ID is empty.
- The bridge replaces tab, carriage return and newline inside a title with a space.
- Episode numbers are passed through as text (`1`, `12`, `12.5`).
- A missing `END` line, or a count that differs from the number of records read, means
  the output was cut off: the operation fails with `engine.parse_failed`.
- Zero records with a correct trailer is a valid empty result.
- The server name is whatever the site sends, and can be a long opaque word that differs
  between sub and dub. It is not shown to the user and not stored as a key.
- The ending of a subtitle URL does not tell the format: the live run had `.vtt`, `.srt` and
  an unknown one.
- The count covers every record line between header and trailer, whatever its tag.
- The `UA` record gives Moonreel the user agent the script passes to curl. (A
  curl-impersonate build sends its browser's own instead.) It is what the download
  manager passes when it fetches a subtitle file itself
  ([06](06-downloads.md#6-finish)). In fallback mode Moonreel reads the same value from
  the script's `agent="…"` assignment line as text; if that line is absent, no user agent
  is set.

### Exit codes

| Code | Meaning | Moonreel's reaction |
|---|---|---|
| 0 | Success (possibly zero records) | Parse records |
| 1 | An upstream function failed; its message is on standard error | Map the message ([Errors](#mapping-upstream-messages)) |
| 3 | `links`: the function found nothing for the requested mode, or its request failed | Map the message if standard error holds one; otherwise `engine.no_sources` |
| 64 | Bad arguments | Bug in Moonreel; `engine.internal` |
| 69 | A required program is missing | `engine.dependency_missing` |
| 70 | Script does not match this bridge | Mark pack as fallback-only, retry the operation in fallback mode once |
| killed | Timeout or cancel | `engine.timeout` or silently dropped |

`miruro_media` returns 1 in both cases of exit 3 and only the message tells them apart, so
Moonreel matches the [message table](#mapping-upstream-messages) first. A stream whose
playlist cannot be fetched is dropped without a message.

**The engine checks the episode number before `links`.** Upstream does that in its main
section, which the bridge does not run, and the site does not refuse an unknown number: in the
live run, episode 99999 gave nine links and exit 0. So in bridge mode the engine compares the
number, as text, with the episode list it holds for the show. If there is no list, or the
number is not in it, the engine fetches the list once and compares again. If the number is
still missing, the operation fails with `engine.invalid_episode` and `links` is not run. In
fallback mode the script does this itself.

### Reference listing

This listing specifies the bridge for ani-cli 5.2.4. It is written from reading the
script and corrected by the offline part of spike
[S1](appendix-b-open-spikes.md#s1-bridge-loading): it passes `shellcheck` and gives
identical output under dash, bash in POSIX mode and BusyBox `sh`. The live run needed no
change to it. Still to come: the macOS system shell and Git for Windows' `sh.exe`.

```sh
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
```

What the spike settled:

- A stream URL may hold `|` or `>`. The bridge takes everything after the first `>` and
  splits the other five fields off from the right. (Upstream's own `select_quality` would
  cut such a URL.) A `|` in the audio or subtitle URL would still be split wrongly.
- Text that a function prints with `info` while its output is being read is not a result:
  the bridge skips every search line without a token and a tab, and every episode line that
  is not a number. The scraping functions of 5.2.4 print none.
- The MAL ID is the last colon-separated field of the token, and is empty when unknown.

## Fallback mode

Fallback mode runs the complete, untouched script as a child process and relies only on
its command-line flags and three hooks (all verified in
[appendix A](appendix-a-ani-cli-reference.md#what-another-program-can-drive)):

- `-S <n>` selects the nth search result and `-e <episode>` selects the episode, so no
  menu appears.
- `ANI_CLI_PLAYER=debug` prints all links instead of playing, then exits 0.
- The menu program is replaceable. When standard input is not a terminal the script
  switches to `rofi` or `dmenu` if either is on `PATH`, so Moonreel puts a directory with
  its own stand-ins named `rofi` and `dmenu` first on `PATH`. They must be there for
  **every** fallback run: without them the script looks for fzf and stops, even when `-S`
  and `-e` leave nothing to choose. Upstream then calls
  `rofi -sort -dmenu -i -p "<prompt>" …` with the choices on standard input.
- After any play, including a `debug` one, the script appends
  `<episode>\tal:<AniList id>\t<title>` to its history file. With
  `ANI_CLI_HIST_DIR` pointing at the scratch folder, that file tells Moonreel the real
  AniList ID and title of what was just resolved.

### The menu stand-in

`engine/shims/rofi` (and an identical `dmenu`) is a POSIX shell script:

1. Find the prompt: the argument after `-p`, or the last argument.
2. Write to the file named by `MOONREEL_CAPTURE`: one line `PROMPT<TAB><prompt>`, then
   standard input unchanged. It writes under a temporary name and renames the file when all of
   it is there, so a list that was cut off, by a full disk for example, leaves no capture.
3. Print nothing and exit 1.

The app carries both files inside its program and writes them into a new folder for every
fallback run, which is removed with the run. That folder is the first on `PATH`: in one that
stays, any other file, named `sed` or `curl` for example, would be run by the script.

Upstream treats the empty answer as "nothing selected" and dies with
`Invalid anime selection` or `Invalid episode selection`. That exit is expected: listing
operations in fallback mode are **capture and abort**.

A list with exactly one entry never reaches the menu (the script selects it itself), which
produces the edge cases below.

### Operations

`<query>` is the whole query as **one** argument, with leading spaces and hyphens removed.
The script joins its arguments with spaces, so the search is the same as with separate
words, but it looks for options in every argument: a separate word `-U` starts its
self-updater and `-d` a download. If nothing is left of the query, the result is empty and
nothing is run.

An episode is passed only when it consists of digits and dots. The script would also take
`-1` (the latest) and ranges; anything else fails with `engine.invalid_episode` before it is
run.

`[--dub]` is passed for every dub-mode operation, whatever the pack's `mode_scope` is. The
lists of a `links` pack do not depend on it, but a show with a single episode does: the script
goes on and resolves that episode, which fails without `--dub` when only a dub exists.

**search**

```
ani-cli [--dub] <query>
```

| What happens | Meaning |
|---|---|
| Capture file has prompt `Select anime: ` and lines `<n> <title>` | The result list. Index is `<n>`, title is the rest of the line. |
| Standard error has `No results found!` | Empty result. |
| Capture file has prompt `Select episode: ` | Exactly one show matched, and the script went on to its episodes. Result is one show with index 1 and an unknown title; use the query text as its title until the first resolve reveals the real one. Keep the captured episode list for the next call. |
| Standard error has `Episodes not released yet!`, `No sources found for`, `Episode is released, but no valid sources!` or `Episode not released!` | Exactly one show matched as well, and the script stopped at that show's problem. The same result; after the first message its episode list is known to be empty. |
| No capture, exit 0, standard output has `All links:` | Exactly one show with exactly one episode; the script resolved it. Result is one show, index 1; the history file gives its ID, title and episode. The links are dropped, because links are never kept. |

**episodes**

```
ani-cli -S <index> [--dub] <query>
```

Capture file with prompt `Select episode: ` holds one episode number per line. If instead
the run ends with `All links:` on standard output, the show has a single episode; read its
number from the history file, after the same check of title and ID as for a resolve (below).
A captured list names no show, so one of another show is noticed only by the resolve.

**resolve**

```
ani-cli -S <index> -e <episode> [--dub] <query>
```

Parse standard output:

```
All links:
<quality> <server> ><url>|<referer>|<origin>|<hls>|<audio url>|<subtitle url>
…
Selected link:
<url>
Audio:
<url or empty>
Subtitles:
<url or empty>
```

Coloured progress lines (`Checking dependencies...` and one about fetched links) come before
the block. Take every line between `All links:` and `Selected link:` and parse it as the
bridge parses `$links`: split the fields off from the right. Ignore the selected link;
Moonreel selects quality itself ([below](#choosing-a-link)) so both modes behave the same. Then read the last line of the
scratch history file: its AniList ID and title belong to this show. If the title differs
from the title Moonreel expected for `(query, index)`, the result order shifted between
calls: that is `engine.result_shifted`. So is an `episodes` or resolve run that ends with
`Invalid anime selection` or `No results found!`: the index came from a captured list, so the
list has become shorter. So is a run for a show whose AniList ID is known when the history
names another ID, unless the user chose that address in "Wrong show?". The known ID is that of
the show that was asked for, also where another show has the same address. If the ID was only
guessed from the title, the guess is wrong and not the list: the run succeeds, and the match is
[corrected](08-metadata-and-trackers.md#matching-a-source-result-to-anilist).

The engine then drops the cached search, the stored address and the show's episode list, which
may have come from the show that is there now. It looks for the show once more
([below](#an-address-of-the-other-mode)) and, if that gives another address, repeats the
operation once. The caller sees `engine.result_shifted` only when that did not help.

### Costs and limits of fallback mode

- Every operation repeats the search; resolve also repeats the episode list. A resolve
  loads three pages, and then one playlist per HLS stream.
- Search results have no IDs. Moonreel matches them to AniList by title
  ([08](08-metadata-and-trackers.md#matching-a-source-result-to-anilist)) and corrects
  the match after the first resolve, when the history file reveals the true ID.
- The `All links` line format changed at past provider switches. If no line between the
  two markers parses, the operation fails with `engine.parse_failed`.

## Exact match

ani-cli's exact-match option (`ANI_CLI_EXACT=1`; 5.2.4 has no flag for it) is a filter in
the script's main program, applied after the search: both the query and each title are
lower-cased, runs of whitespace are collapsed to one space, the ends are trimmed, and
only titles equal to the query are kept. The bridge calls the search function directly
and so bypasses that filter.

Moonreel therefore applies the same filter itself, in Rust, to the result list in both
modes, and never sets `ANI_CLI_EXACT`. In fallback mode this also keeps `-S <index>`
meaning "the nth result of the unfiltered list", which is the list Moonreel captured.

## Choosing a link

Both modes return the full list of links. Moonreel then applies the same rule ani-cli's
`select_quality` applies in 5.2.4, so behaviour matches the terminal. A quality looks like
`1080p`, `480` or `default`; its number is the digits it starts with.

1. Order: links are already sorted by quality, highest first (numeric, stable). Moonreel
   re-sorts the same way: numeric quality descending, non-numeric (`default`) last,
   original order kept within a quality.
2. `Best` → the first link. `Worst` → the last link whose quality starts with a 3- or
   4-digit number. `Height(n)` → the first link whose quality field starts with `n`
   (upstream looks for the text anywhere in the line, which can also hit a URL).
3. If nothing matches, use the first link and report `quality_fallback: true` so the UI
   can say "1080p not available, playing 720p".
4. Subtitle preference: if the chosen link has no subtitle URL and another link of the
   same quality has one, take that one instead.

A link whose video or audio address is not `http` or `https` is dropped before this rule, and
such a subtitle address is taken out of its link: players and download tools open local files
and protocols of their own through the same door. When no link is left, the resolve fails with
`engine.no_valid_sources`.

The player and download manager receive the chosen `StreamLink` and the list of
qualities available, so "change quality" does not need another resolve.

**Links expire.** A `StreamLink` is used immediately and never stored beyond the session.
Anything that needs a link later (resume after pause, retry, quality change after a long
pause) resolves again.

## Caching

| Data | Kept for | Key | Invalidated by |
|---|---|---|---|
| Search results | 10 minutes, in memory | provider, engine mode (bridge or fallback), query, and sub/dub only when `mode_scope` is `all`. The exact-match filter is applied after the cache | Pack change; `engine.result_shifted` for that query, compared as the script gets it, without leading spaces and hyphens |
| Episode list | 30 minutes in memory; persisted with a timestamp so the show page can render instantly and refresh behind. A list without episodes is not kept and replaces none | provider, AniList ID (the source ref for a show without one, whose list is in memory only), and sub/dub only when `mode_scope` is `all` (otherwise stored once under the mode `any`) | Pack change (a persisted list then counts as old); manual refresh; a resolve in fallback mode that says the episode is not there; `engine.result_shifted`; another address for the show, unless the source has confirmed both. The last three delete the persisted list |
| Source ref for an AniList ID | Until the provider changes | provider, AniList ID | Pack change with a different provider; "Wrong show?" re-match; `engine.result_shifted` |
| Stream links | Not cached | | |

## Opening a show that was not found through search

Home, the watchlist and history hold AniList IDs. To play such a show the engine needs a
source ref:

1. Look up the cached source ref for this provider. If present, use it.
2. Otherwise search the source by title, trying in order: AniList English title, romaji
   title, then each synonym, stopping at the first search that contains a match.
   - Bridge mode: a match is a result whose AniList ID equals the wanted one. Exact.
   - Fallback mode: a match is a result that [08](08-metadata-and-trackers.md#matching-a-source-result-to-anilist)
     calls sure, not a tentative one. Of several that score alike it is the one spelled as AniList
     spells the show; without one, the next title is tried. It is stored with `verified = false`
     and no `confidence` until the first resolve confirms the ID: the ID is known here, the
     address is what may be wrong. A search with a single result does not tell its title.
     That result is taken only when no other title finds a sure match: the first one that came
     alone.
   - A result that the source has named as another show's, in a resolve of this run or an
     earlier one, or that the user has chosen for another show, is passed over, and the
     remaining titles get their turn.
3. No match after all titles: the show page says "Not available from the current
   source", keeps all metadata visible, and offers manual search.

At most three searches are made per show per hour for this purpose. The limit protects the
source, so a search that never got there does not count: no connection, a missing program, a
pack that cannot be used. One that was broken off counts, because it may have got there. Two
callers that look for the same show take turns, and the second one uses what the first has
found.

A show can get another address while a search, a list or a resolve for it goes on, such as one the
user chooses. That one stays: what the older work finds, fetches or confirms is kept only if the
show still has the address the work began with.

When the first resolve names another show, the address was wrong and not the ID. It is stored
for the show it belongs to, with `verified = true`, it is taken from the wanted show together
with the title that came with it, and the search goes on with AniList's titles.

### An address of the other mode

A bridge token means nothing to the script's command line, and a query with an index means
nothing to the bridge. When a pack changes its mode, every address the page still holds is of
the wrong kind. `source_refs` therefore has room for one address of each mode, and the
engine translates:

1. Use the stored address of the active mode, if there is one.
2. Otherwise search for the show by the title its source gave it. If that is not known or
   finds nothing, go on with AniList's titles as above, except for an address the user chose.
3. From a search by the source's own title, take the result with the show's AniList ID, or
   the only result with an equal [normalised](#exact-match) title and no other ID. Two results
   with that title cannot be told apart, so neither is taken. Where a search has a single
   result, its title is unknown and the show is taken: the next resolve compares its title and
   ID.
4. Store the address. A show without an AniList ID has only its row in `unmatched_shows`,
   which moves to the new address; when the bridge has named the show, the old address is
   stored with that ID. When nothing fits, the operation fails with `engine.result_shifted`.

The same steps, without the first, find a show again after `engine.result_shifted`. The
searches count towards the three per show and hour above.

**Known limit.** An address does not say whether its index comes from a search for sub or for
dub. With `mode_scope` `links` both give the same list. With `all`, which today only an
untested pack has, the index of one list can point at another show in the other: the resolve
notices that and looks for the show again, a list of several episodes does not.

## Mapping upstream messages

ani-cli reports problems as coloured text on standard error followed by exit code 1.
Moonreel strips ANSI escapes and tries these rows from top to bottom (all verbatim from
5.2.4, compared character for character on 2026-12-26). The order matters: when a request
fails while resolving in fallback mode, the script prints the request's error and then
`No sources found for`. Other lines may be mixed in, such as `tput: not found`. A run that
exits with 0 has succeeded, in either mode, whatever it printed there.

| Standard error contains | Error code | Shown as |
|---|---|---|
| `Blocked by cloudflare` | `engine.cloudflare_blocked` | Blocked by the site's protection; offers to install curl-impersonate |
| `Connection error: could not fetch` | `engine.network` | Could not reach the source |
| `Request failed: HTTP <code> from` | `engine.http_status` (param `status`) | The source answered with an error |
| `No results found!`, in a run with `-S` | `engine.result_shifted` | Finding the show again |
| `No results found!` without `-S` | none | Empty result |
| `Episodes not released yet!` | `engine.no_episodes` | No episodes yet |
| `No sources found for` | `engine.no_sources` (param `mode`) | No sub/dub version; offers the other one |
| `Episode is released, but no valid sources!` | `engine.no_valid_sources` | Released but nothing playable yet |
| `Episode not released!` | `engine.episode_not_released` | Not out yet |
| `Invalid episode!`, `Invalid range`, `Out of range` | `engine.invalid_episode` | Refreshes the episode list |
| `Program <x> not found` | `engine.dependency_missing` (param `program`) | Opens the tools setup |
| `Invalid anime selection`, in a run with `-S` | `engine.result_shifted` | Finding the show again |
| `Invalid anime selection` without `-S`, `Invalid episode selection` | none when the capture file holds the list; otherwise `engine.parse_failed` | |
| Anything else, or exit 1 with empty standard error | `engine.upstream_failed` (detail keeps the text) | Something went wrong in the source script |

`Episode not released!` and `Out of range` cannot appear in the runs Moonreel makes: the
script checks the episode number first (`Invalid episode!`), and a debug run ends before the
menu that prints the other. With `-S`, `Invalid anime selection` means that the index is larger
than the number of results.

The full catalogue with user messages and actions is in
[10-errors-and-recovery.md](10-errors-and-recovery.md).

## Health

Every engine operation writes a row to the health log: time, operation, pack, mode,
outcome code, duration and a hash that tells one show from another (for a search, one query
from another; a search the engine makes for a show has that show's). Nothing is written for an operation that was cancelled or answered from a
cache, nor for the bridge's offline `selftest`: they say nothing about the source. An
operation that changed the mode or searched again and went on is one row, with its final
outcome; the search has a row of its own. Two things follow from the operations.

**Self-test** (Settings → Engine → Test; for a new pack of the manifest, beside the active one, the
next time the user uses the source or clicks ([12](12-updates.md#the-test-of-a-new-pack)); and after the
escape hatch. Never at a start or on a timer, which must not contact the source):

1. Search for the reference title (`selftest_title` of the pack's entry in the manifest or in
   `bundled.json`), expect at least one result.
2. List episodes of the first result, expect at least one.
3. Resolve the first episode, sub, expect at least one link whose URL starts with
   `http`.

The test asks the source, not a cache. It stops at the first step that fails and reports each
step's outcome and duration. A mismatch switches the pack to fallback mode within the step, as
in any other operation, and the test goes on there.

**"Source may have changed" banner.** Shown when, within 10 minutes, at least three
operations on at least two different shows failed with `engine.parse_failed`,
`engine.no_valid_sources`, `engine.http_status` or `engine.upstream_failed`, and nothing that
succeeded in between speaks against them. HTTP 5xx, 408 and 429 do not count: a source that is down
or has had enough says nothing about the engine, and the banner would let a pack that failed its
test replace one that works ([12](12-updates.md#the-test-of-a-new-pack)). A success clears the failures of its own step and of the
steps before it (search, episodes, links): when only the links are broken, each search for the next show
still works, and must not hide it. An operation that failed only because its own search for the
show failed is not counted next to that search. The banner offers "Check for engine update" and, if none
is available, "Try newest ani-cli (untested)" ([12](12-updates.md#the-escape-hatch)). It
goes when no counted failure is left; a show without episodes is an answer and counts as a success. The
failures are counted in memory, so a new start begins without a banner. The host tells the
page with `moonreel://engine/health-banner`: level `warning` and code
`engine.source_changed`, then `null`. It is part of `app_bootstrap` too, so that a
page that is loaded again shows the same.

## What changes when upstream changes

| Upstream change | Effect on bridge mode | Effect on fallback mode | What to do |
|---|---|---|---|
| Bug fix inside a scraping function | None | None | Publish a pack with the new script and the same bridge |
| Function renamed, or new provider (new function names, new globals) | Exit 70; pack runs in fallback mode | None, unless the `All links` format changed | Write a new bridge (a small file), publish a pack |
| `All links` line format changes | Bridge output changes or exit 70 | `engine.parse_failed` until the app's parser knows the format | New bridge; if fallback parsing must change, an app release |
| `# MAIN` marker removed or code moved above it | Exit 70 | None | New bridge with a different loading rule |
| Flags `-S`, `-e`, `--dub` or `ANI_CLI_PLAYER=debug` removed | None | Fallback mode stops working | App release; until then bridge mode only |
| Menu hook behaviour changes | None | Listing in fallback mode breaks | App release |
| New dependency (a new program the functions call) | Exit 69 or upstream failure | Same | Add the tool to managed tools, publish manifest |
| Script split into several files | Pack format no longer fits | Same | App release with a new pack format |

To keep the parsers honest, every fallback-mode parser and the bridge protocol parser are
tested against recorded outputs from each supported ani-cli version
([15-testing.md](15-testing.md#engine-fixtures)).

## What the engine deliberately does not do

- It does not call ani-cli's `-d`, `-c`, `-N`, `-U`, `-l` or `-D`. Downloads, history,
  airing times, updates and logs are Moonreel's own.
- It does not use ani-cli's player launching, so `ANI_CLI_PLAYER`, `--skip`, `--vlc`,
  `--syncplay` never reach the script. Moonreel builds the same player arguments itself
  ([05](05-player.md#arguments-moonreel-passes)).
- It does not parse or depend on the site's HTML. If a scraping function breaks, the fix
  comes from upstream.
- It does not retry automatically, except once after a bridge mismatch and once after it found
  a show at [another address](#operations). Retrying is the
  caller's decision, because each attempt costs the site several requests.
