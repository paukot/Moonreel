# Appendix B. Open spikes

These documents were first written from official documentation and other projects'
write-ups, before anything was run. A spike is a short throwaway experiment that turns one
of those readings into a fact. Each has a question, a way to answer it, what counts as a
pass, and what changes if it fails.

When a spike is done, write the result under it (date, versions, outcome) and correct any
document it contradicts. Where a part was built before its spike was run, the spike says
what the code does and what nobody has seen yet: code that exists is not a result.

Spikes that asked only about systems Moonreel no longer has are gone with those systems
([D4](17-decisions.md)). Their numbers, S1 to S3, S6, S7, S10, S13, S14, S20 and S22, are
not used again.

**Who runs them.** Most spikes use no network or only public APIs, and whoever builds the
app can run them. S9, S11 and the signed-in parts of S12 and S21 need a real account with a
service: a person signs in, never an agent. S15, S18 and what is left of S8 and S19
need a Steam Deck or a graphics card that the build machine does not have.

| ID | Question | State | Needed before | Risk if wrong |
|---|---|---|---|---|
| [S4](#s4-mpv-control-socket) | Do the mpv socket commands behave as written, across versions? | Closed | | Medium |
| [S5](#s5-flatpak-mpv) | Can Moonreel control Flatpak mpv through the socket? | Closed | | Low |
| [S8](#s8-in-window-player-on-linux) | In-window player on Linux | Built; seen on one Wayland desktop only | [Stage E](16-roadmap.md#stage-e-finish) | Medium |
| [S9](#s9-anilist-sign-in) | Does AniList's implicit grant work with a custom-scheme redirect? | Open | [Stage D](16-roadmap.md#stage-d-accounts) | Medium |
| [S11](#s11-myanimelist-sign-in) | MyAnimeList token lifetime, list endpoints | Open | Stage D | Medium |
| [S12](#s12-kitsu-api) | Is everything written about Kitsu's API true? | Open | Stage D | Low |
| [S15](#s15-keychain-on-steam-deck) | What does the keychain do in Gaming Mode? | Built; not run on a Deck | Stage D | Low |
| [S16](#s16-deep-links-and-single-instance) | Do deep links arrive for packages and the AppImage? | Chosen without the plugin; no link from a browser tried | Stage D | Medium |
| [S17](#s17-designmd-tooling) | Does the DESIGN.md linter accept the file, and is its Tailwind export usable? | Closed | | Low |
| [S18](#s18-steam-deck-input) | Gamepad input and detection under Gaming Mode | Built; not run on a Deck | Stage E | Medium |
| [S19](#s19-mpv-inside-the-appimage) | Can the AppImage carry a working mpv? | Passes on Linux; the app does not find that mpv | Stage E | Medium |
| [S21](#s21-small-api-facts) | AniSkip response shape; AniList token lifetime | Passed; the token's year is from the documentation | Stage D | Low |
| [S23](#s23-end-to-end-driver) | Can the built app be driven end to end in CI? | Passed on a desktop; no flow can start today | Stage E | Low |
| [S24](#s24-a-floating-bar-and-artwork) | Does a bar floating over the content leave focus clear, and does a picture behind a long grid scroll evenly? | Closed | | Medium |
| [S25](#s25-caching-of-moonreel-img) | Does WebKitGTK cache a custom scheme's answers when told to? | Closed | [Stage B](16-roadmap.md#stage-b-foundations) | Medium |
| [S26](#s26-the-redirect-myanimelist-accepts) | Which redirect does MyAnimeList accept? | Closed by reading | Stage D | Medium |
| [S27](#s27-view-transitions-in-the-linux-webview) | Does WebKitGTK run same-document view transitions smoothly on a Steam Deck? | Done: no, by the limit set, on a faster machine too. A new screen fades in | Stage E | Low |

---

## S4. mpv control socket

**Confirm** ([05](05-player.md#protocol)): setting per-file options as properties before
`loadfile` works on the oldest supported mpv and the newest (the `loadfile` argument list
changed between versions, which is why the documents avoid passing options through it);
`audio-files`, `sub-files` and `http-header-fields` accept JSON arrays; `keybind` plus
`script-message` reaches the client as a `client-message` event; `show-text` and writing
`chapter-list` work; which mpv version is the
real minimum.

**Pass:** a 50-line test client plays a stream with a referer, separate audio and a
subtitle file.

**If it fails:** pass per-file options as command-line options by restarting mpv per
episode (slower, always works).

**Result (2026-12-26): closed.** Passed with the changes now in [05](05-player.md#protocol); no restart per episode is
needed.

Versions: mpv 0.42.0 on the host (CachyOS, FFmpeg 9.1); 0.34.1 (Ubuntu 22.04), 0.35.1
(Debian 12), 0.37.0 (Ubuntu 24.04) and 0.40.0 (Debian 13) in containers with
`--network=none`. A throwaway Node client started
`mpv --idle=yes --force-window=immediate --keep-open=no --no-terminal --vo=null --ao=null
--config-dir=<scratch> --input-ipc-server=<socket>` and served ffmpeg-made clips (HLS
video, separate audio, a WebVTT subtitle) from a local server that logged request headers.

| Point | Answer, the same on every version unless it says otherwise |
|---|---|
| Options as properties before `loadfile` | Work. Referer and Origin reach the playlist, the segments, the audio and the subtitle |
| JSON arrays for `audio-files`, `sub-files`, `http-header-fields` | Accepted; URLs holding `,`, `:` and `;` arrive whole |
| What carries into the next file | All of `referrer`, `http-header-fields`, `audio-files`, `sub-files`, `force-media-title`, `start`, plus `pause`, `speed`, `aid` and `sid`. Writing the values read at connect clears them |
| `demuxer-lavf-format` | On 0.34.1, 0.35.1 and 0.37.0 it breaks every later load if it was ever written as a property: after `hls`, writing `""` (also with `set` or `options/`) does not unset it, and after writing `""`, the value a `loadfile` option restores is that same broken string. As an `options` entry of a `loadfile` with named arguments, and never written otherwise, it works and is undone on all five |
| Forced `hls` with a separate file | An HLS audio playlist loads; a plain audio file or a subtitle file is dropped silently |
| `start` or a seek after loading | Both land. `start` skips the segments in between, which the seek had already requested |
| A position saved by watch later | Beats `start` (resumed at 15 s when 5 s was asked); `resume-playback=no` stops that |
| Removing a `keybind` | No way: binding `ignore` or `""` over it silences the key and hides the user's binding. An input section (`define-section`, `enable-section`, then empty contents) restores it, and two sections come and go independently. Later: binding the command that `input-bindings` gave before works as well, without the deprecated sections, for a user's, a built-in and an unbound key (0.35.1, 0.42.0) |
| `keypress` | Delivers `client-message` with `args` `["moonreel", "skip"]`; `N` also triggers a `Shift+n` binding |
| `show-text`, `chapter-list`, `observe_property` for the 11 names | All accepted. The next file starts with no chapters |
| Order of events around a seek (0.42.0) | `seek`, then `time-pos` with the new position, then `playback-restart`, both while playing and while paused |
| Errors | A missing file gives `end-file` with reason `error`, `file_error` `loading failed` |
| Minimum version | 0.35 stays. 0.34.1 passed too, except that `start` put the HLS clip at 25 s when 10 s or 20 s was asked (also without the socket); nothing older was tried |

Added when the back end was built, with 0.35.1 and 0.42.0:

| Point | Answer |
|---|---|
| A server that answers 404 or 403 or drops the connection halfway, plain file and HLS | `end-file` with reason `eof` and no error, 18 to 20 s before the end of a 40-second clip. A real end comes 0.02 to 0.08 s before it. The rule for a real end is in [05](05-player.md#resume-watched-and-next-the-rules) |
| A server that stops sending without closing | `paused-for-cache` stays true; no end within 45 s, longer was not tried |
| The answer to `loadfile` | Carries `playlist_entry_id`, as do `start-file` and `end-file` |
| `force-window=no`, then `stop` | Closes the window and keeps the process. On 0.35.1 not when nothing was playing any more |
| `${…}` in an array or named command | Not expanded |
| A real window (0.42.0, Wayland) | Opens, shows the title and the countdown, and goes after `stop` |

Not tested: Flatpak mpv ([S5](#s5-flatpak-mpv)) and hardware decoding.

## S5. Flatpak mpv

**Confirm:** `flatpak run --filesystem=xdg-run/moonreel io.mpv.Mpv --input-ipc-server=…`
creates a socket Moonreel can open.

**If it fails:** that player becomes launch-only.

### Result: 2026-12-27, passes

CachyOS, Flatpak 1.18.6, `io.mpv.Mpv` 0.42.0 from Flathub (user installation), with no window
and clips served from loopback. The app's permissions as installed include `network`,
`filesystems=xdg-run/pipewire-0:ro;/tmp;host:ro;…`.

| Point | Answer |
|---|---|
| Socket in a passed runtime folder | Connected; mode 600 in a 700 folder. Properties, `loadfile`, `keybind`, `keypress` and `quit` work |
| Referer, Origin, separate audio, subtitle | Reach the server on all three requests |
| Folder not passed, or missing before the start, or under the home folder | `Could not bind IPC socket`, and mpv **keeps running** |
| `--filesystem=<absolute path>` | Works for a folder under `~/.cache` and one under `$XDG_RUNTIME_DIR`, so one rule covers both places a socket can be |
| Files the sandbox reads | `~/.cache`, `/tmp` and the passed folder. Not the rest of the runtime folder |
| `--input-conf=<file under ~/.cache>` | Read. Moonreel writes no input file |
| Configuration folder | `~/.var/app/io.mpv.Mpv/config/mpv` |
| The `pid` property | The pid inside the sandbox, not the host's |
| `SIGTERM` or `SIGKILL` to the process group | `bwrap`, `bwrap` and `mpv` all end |
| The same to `flatpak run` alone | The sandbox **runs on** and its socket answers |
| A file on the command line, no socket | Plays and ends by itself at the end, with referer and Origin |
| Exit codes | mpv's own, through `flatpak run` |
| `flatpak run io.mpv.Mpv --version` with `PATH` and `HOME` alone | Works, exit 0 in 52 ms. Without the app installed: exit 1, nothing is asked |

`flatpak ps` went on listing instances after their processes were gone: it cannot say whether
mpv runs. Not tested: a real window and sound output, hardware decoding, a system-wide
installation, user overrides that take `host:ro` or `network` away, a cold start after a reboot.

## S8. In-window player on Linux

**Confirm:** the GTK overlay arrangement works under X11, Wayland (GNOME and KDE) and
gamescope, on Intel, AMD and Nvidia drivers; and each reported problem in
[05](05-player.md#the-video-surface) has a working answer.

**If it fails on some setups:** the start-up check reports `init_failed` there and the
external player is used. That is an acceptable outcome.

### Result: 2026-12-28, built; passes on one Wayland desktop

System libmpv 2.6.0 (mpv 0.42.0), linked through `libmpv2` 7.0.1 with its `render` feature,
against `gtk` 0.19 and `webkit2gtk` 3.1.

What the code does (`crates/player/src/embedded/`, `src-tauri/src/video_surface.rs`), read
again on 2026-12-30:

| Point | Answer |
|---|---|
| Arrangement | A `GtkOverlay` holds a `GtkGLArea` under the page, whose background is made transparent while a video shows |
| Drawing | libmpv's render API draws into the area. The OpenGL functions come from EGL on Wayland and from GLX on X11, by the session's type |
| The check at start | libmpv is started once with `vo=libmpv`, `config=no` and the C numeric locale; the answer is kept. A failure is `init_failed`, and the external player is used |
| The mini player | The same surface at 320×180 |
| Tests | Four. Two of them start the real libmpv; none draws a frame into a window |

Not seen by anybody: X11, GNOME, gamescope, Intel and Nvidia graphics, more than one
graphics card, and a Steam Deck.

## S9. AniList sign-in

**Confirm** ([08](08-metadata-and-trackers.md#service-details)): AniList accepts a
custom-scheme redirect URI for a client; the implicit grant's token arrives in the URL
fragment and survives the system's deep-link hand-off; otherwise the "pin" style
redirect and paste field work.

**If it fails:** paste field only. Still acceptable.

**Open. Known from the code on 2026-12-30** (`crates/trackers/src/anilist.rs`):

- The sign-in asks for the implicit grant (`response_type=token`) with the redirect
  `moonreel://auth/anilist`.
- The token and `state` are read from the fragment of the link, or from its query when
  there is no fragment. The paste field exists and takes the same text.
- AniList's documentation allows any address as a redirect, a custom scheme among them, and
  names the page `https://anilist.co/api/v2/oauth/pin`, which shows the token. It says nothing
  about `state`. **If AniList does not send it back, no link is accepted**, and a sign-in ends
  by pasting.
- When the token ends is read from the token ([S21](#s21-small-api-facts)).
- No client is registered yet ([08](08-metadata-and-trackers.md#client-identifiers)), so no real
  sign-in has been recorded.

## S11. MyAnimeList sign-in

**Confirm:** a client registered without a secret can exchange the code; real token
lifetimes; the list endpoints and field names written from memory in
[08](08-metadata-and-trackers.md#service-details). Which redirect MyAnimeList accepts is
[S26](#s26-the-redirect-myanimelist-accepts).

**If the exchange needs a secret:** MyAnimeList cannot be built into a public client, and
each user registers a client of their own.

**Open. Known from the code on 2026-12-30** (`crates/trackers/src/mal.rs`):

- Authorization code with PKCE, method `plain`, and the redirect
  `http://127.0.0.1:24873/callback`, or `moonreel://auth/mal` where the port is taken.
- The code is exchanged at `https://myanimelist.net/v1/oauth2/token` with the client ID
  and no secret.
- The answer's `expires_in` is stored, and the token is renewed a day before it runs out, or a
  tenth of its life before. MyAnimeList's documentation says an hour in the text and 28 days in
  its example; what it really answers has not been recorded. The refresh token lasts a month and
  works once.
- Tests run against a local mock server only. No client ID is in the repository, so no
  real sign-in has been recorded.

## S12. Kitsu API

Kitsu is asked without an account, for the titles, synopses and air dates of episodes
only ([08](08-metadata-and-trackers.md#kitsu-titles-of-episodes)). What the code relies on was written from memory:
the host `kitsu.app` and the path `/api/edge`, the lookup
`/mappings?filter[externalSite]=anilist/anime&filter[externalId]=<id>`, the list
`/anime/<id>/episodes` in pages of 20, the field names of an episode, its rate limits and
its terms of use.

**Confirm:** read the current documentation and make one real call of each kind.

**If the lookup or the list is gone:** episodes are shown by their numbers, as they are
when Kitsu has no answer; nothing else depends on it.

**Open. Known from the code on 2026-12-30** (`crates/catalog/src/kitsu.rs`): at most five
pages are read for a show, each with a limit of 12 s. No test covers it, and no live call
has been recorded. Kitsu as a tracker, with a sign-in, is not built.

## S15. Keychain on Steam Deck

In Gaming Mode and Desktop Mode: is a Secret Service available to an AppImage? Does the
`keyring` crate fail fast or hang when none is? Confirm the file fallback and the
move-back ([07](07-data-and-storage.md#secrets)).

### Result: 2026-12-30, built; not run on a Steam Deck

What the code does (`KeychainTokenStore` in `crates/trackers/src/secrets.rs`):

| Point | Answer |
|---|---|
| Reading | The keychain first. When it has no entry, the file is read, and a token found there is moved back into the keychain on that read |
| Any other error of the keychain | The file `tracker-tokens.json` is used, with mode `0600`, written under a temporary name and renamed |
| A keychain that does not answer | **Not handled.** No call to the keychain has a time limit, so "fail fast or hang" is still the question |
| Telling the user | Nothing does. The text `keychain_unavailable` is in the locale files, and no code sends it |
| Tests | The file store only. The keychain path has none |

Not run: anything on a Steam Deck, in either mode, and an AppImage on a desktop without a
Secret Service.

## S16. Deep links and single instance

**Confirm:** a `moonreel://` link opened by the browser starts or focuses the app and
delivers the full URL (including a `#fragment`), for the packages and
for the AppImage with its self-written desktop file; the
single-instance plugin forwards it to the running app.

**If fragments are dropped somewhere:** AniList uses the paste field there.

**Chosen on 2026-12-30, not yet tried with a browser:** no deep-link plugin. The single-instance
plugin hands the arguments of a second start to the running app, a first start reads its own,
and Tauri's command line tool writes the scheme into the desktop files from its setting alone
([G98](17-decisions.md), [11](11-platforms-and-packaging.md#desktop-files-and-links)). Read from
the source of the tool; no package has been built and opened by a link since.

- Any program can open such a link, so a link is taken only while a sign-in is waiting, for ten
  minutes, and only with the `state` that was sent (`crates/trackers/src/sign_in.rs`).
- To try: a link from Firefox and from a Chromium for each package, for the AppImage with its own
  entry, with the `#fragment` still there.

## S17. DESIGN.md tooling

Run the DESIGN.md linter on [`DESIGN.md`](../DESIGN.md) and its Tailwind export
([18](18-design-workflow.md)). The format is an alpha; the file was written from the
specification without running the tool (nothing was installed while writing these
documents). The tool is published on npm as `@google/design.md` (0.5.0 on 2026-12-25). Its package
states no licence (the repository's is Apache-2.0), so the npm licence check needs a
recorded exception for it.

**If the linter rejects parts of it:** adjust the file to the tool, or keep the file as
written and generate the theme with a small script of the project's own. The tokens and
rules do not change either way.

**Result (2026-12-26): closed. The linter is used, the exporter is not.**

Versions: `@google/design.md` 0.5.0, Node 24.24.0, Linux. Run on a copy of `DESIGN.md`
in a scratch folder:

```bash
npm install --ignore-scripts @google/design.md@0.5.0
npx --no-install design.md lint DESIGN.md
npx --no-install design.md export --format css-tailwind DESIGN.md
```

- **Lint passes:** exit 0, no errors, 40 warnings. The `light` colour group and the
  `motion` block are accepted. 37 warnings are colour tokens that no component token
  references, one is the absent `primary` colour, and two report a 1.00:1 contrast for
  `accent` on `accent-subtle` because the tool does not blend the alpha value. Contrast
  stays the job of `design:contrast`.
- **The Tailwind export does not fit** the CSS in
  [18](18-design-workflow.md#the-generated-theme): sizes are in px; line heights are
  separate `--leading-*` variables instead of being paired with `--text-*`; light colours
  become `--color-light-*` inside `@theme`, with no `[data-theme="light"]` block; there
  are no durations, easings, shadows, or controller and reduced-motion blocks; and it adds
  `--spacing-*` variables that the theme must not have.

So `design:export` is the project's own `scripts/design-export.mjs`.

## S18. Steam Deck input

**Confirm:** `gilrs` sees Steam Input's virtual gamepad for a non-Steam game in Gaming
Mode; which environment variables identify Gaming Mode; the window gets focus and the
right size under gamescope; what the Steam button chords do to the app; and that gamepad
events still reach Moonreel while an external mpv window is in front (controller remote,
[14](14-i18n-and-accessibility.md#input-modes)).

**If `gilrs` sees nothing:** ship a Steam Input layout that sends keyboard keys, since
the keyboard path covers every action.

### Result: 2026-12-30, built; not run on a Steam Deck

What the code does (`src-tauri/src/gamepad.rs`, `src/nav/useGamepad.ts`):

| Point | Answer |
|---|---|
| Reading | `gilrs`, polled about 60 times a second on a thread of its own, sent to the page as `moonreel://input/gamepad` |
| Sticks and held buttons | A dead zone of 0.5; a held direction repeats after 400 ms and then every 110 ms |
| Gaming Mode | Taken from `SteamDeck=1` or `SteamGamepadUI=1` in the environment |
| An external player in front | Input goes to a controlled player while `ui.controller_remote` allows it |
| Kind of controller | By the maker's USB number (`054c`, `057e`, `28de`, else Xbox), for the signs of the hint bar |
| Tests | In the host the axes, the held buttons and the kinds; in the page the rules of the focus, the buttons on Home, the setup and the watch screen, and the hint bar |
| Tried | Every screen at 1280×800 in the mock mode, in WebKit, with the events the host would send and nothing else: Play on Home, a filter in Browse, an episode on a show page, a score in the list editor, the search with the on-screen keyboard, the settings, the setup and the controls of the watch screen are reached. Home and a show page also at 640×480 and 2560×1440 |

Not shown by anything: what a controller of any make really sends, that `gilrs` sees Steam Input's virtual gamepad, that the two
variables are set for a non-Steam game, focus and size under gamescope, and what the Steam
button chords do.

## S19. mpv inside the AppImage

**Confirm** (design decision G21): an `mpv` executable and its libraries can be added to
Tauri's AppImage and run on a distribution older and newer than the build image,
including a Steam Deck; resulting size; hardware decoding still works.

**If it fails:** the AppImage relies on an mpv of the system, or on Flatpak mpv on the
Deck.

### Result: 2026-12-27, passes on Linux, the Steam Deck not tried

The AppImage built in the Debian 12 image, with mpv 0.35.1 and its FFmpeg. A test clip
(H.264 and AAC) served as the file to play. An older distribution than the build image is
not possible: its glibc 2.36 is the floor.

| Point | Answer |
|---|---|
| Newer distributions | Debian 13, Ubuntu 24.04 and Fedora 45 (containers with a desktop's libraries) and CachyOS: no library missing, mpv starts and plays the clip |
| Size | 155 MiB, 496 MB unpacked. What only mpv needs is 114 libraries, about 155 MB unpacked and 52 MB compressed on their own |
| Hardware decoding | AMD graphics, `--hwdec=vaapi-copy`: works with the system's `libva` |
| The same with the build image's `libva` inside | `vaapiInitialize` fails and mpv decodes in software. So `libva` and `libvdpau` are left out |
| Mounting and drawing | The image mounts through FUSE, and `--vo=gpu` draws the clip with the system's Mesa on a virtual display |
| Sound | `--ao=pipewire` lists the PipeWire, PulseAudio and ALSA devices |
| What the AppImage's start script exports | All of it is taken out again of what a player gets |
| What a bare system must have | For mpv also JACK, PipeWire, libusb, GMP, `libva` and `libvdpau`, which the containers had installed. On Debian 13, `libgpg-error0` and `libcom-err2` too |
| The app itself | With a virtual display and no network: it starts, and WebKit's processes run from the image |

Not tested: a Steam Deck, Intel and NVIDIA graphics, a real window or sound output.

**Since then (2026-12-30): the running app does not find that mpv.** The lookup takes a
path for the image's mpv (`Discovery::with_bundled_mpv`), and only tests give it one: the
host never does. Discovery also searches the `PATH` the app was started with, as it is.
Whether the image's start script puts its own folder there, so that the mpv is found
anyway, has not been tried ([11](11-platforms-and-packaging.md#discovery)).

## S21. Small API facts

- AniSkip: one live call to confirm the response field names in
  [08](08-metadata-and-trackers.md#aniskip).
- AniList: the access-token lifetime, and that `id_in` returns adult-flagged entries
  when no `isAdult` filter is given (Moonreel relies on reading the flag to hide them).

**Result (2026-12-26): AniSkip and `id_in` pass. AniList's token lasts a year, by its
documentation (2026-12-30).** One
request to each service, by hand:

| Point | Answer |
|---|---|
| AniSkip response | `/v2/skip-times/5114/1` with the five types and `episodeLength=0` answered 200 with `found`, `results` (`interval.startTime`, `interval.endTime`, `skipType`, `skipId`, `episodeLength`), `message` and `statusCode` |
| `id_in` without an `isAdult` filter | Returns adult-flagged entries: 197 entries for 200 IDs, 10 of them flagged |
| AniList rate limit | `X-RateLimit-Limit` was 30. `X-RateLimit-Remaining` was 26 after that one request, which held four aliased pages: each alias may count as a request. Seen once |

## S23. End-to-end driver

Drive the built app on a Linux CI runner with a virtual display; run one flow ten times.

**If it is flaky:** end-to-end flows become scripted manual checks
([15](15-testing.md#end-to-end)).

### Result: 2026-12-27, passes on a desktop; on a CI runner since 2026-12-30

`tauri-driver` is not needed: `WebKitWebDriver`, the program behind it, drives the app directly, with
`fetch` as the client. The window system is KWin without a screen, in a network namespace of the
flow's own ([15](15-testing.md#the-flows)). WebKitGTK 2.54.6, KWin 6.8.4, Node 26.

- The flow `watch`, ten times in a row, one at a time: 10 of 10, 4.5 s each.
- All six flows eight times, four side by side: 48 of 48 in 79 s.
- All six flows five times, eight side by side, to press on the waits: 30 of 30 in 32 s.

**Since then (2026-12-30): seven new flows.** Those above were written for the app as it was and
are gone. The new ones ([15](15-testing.md#the-flows)) ran five times each, five side by side:
34 of 35. The one that failed was a request on a connection that the mock closed at that
moment, since Node closes an idle one after 5 s. The mock now leaves them open, and `sync`, the
flow with the pauses, then passed 12 times of 12.

**The first run on a CI runner (2026-12-30).** Ubuntu 24.04, KWin 5.27, libmpv 0.37, OpenGL by
llvmpipe: the packages, KWin without a graphics card and the user namespaces work, and six of the
seven flows passed. `in-window` failed and had found a fault of the app: the file was loaded before
libmpv could draw ([05](05-player.md#the-video-surface)).

**A start in about fifteen was never answered (2026-12-30).** wry 0.58 allows a driver when it
makes the web context, and connects to `automation-started` last, when the web view is made.
A `WebKitWebDriver` that asks in between waits for ever: 2 of 29 starts, and 3 of 36. The
driver now gives a start 10 s and then starts the app anew. `scripts/perf.mjs` drives a
release build this way.

## S24. A floating bar and artwork

In the Linux WebView: does `scroll-padding-top` on the scroller keep a focused control clear
of a bar that floats over it (Shift+Tab upwards, `scrollIntoView` with `start` and
`nearest`, `focus()`), and does a long grid scroll evenly over a still picture under the
wash of [`DESIGN.md`](../DESIGN.md#colors)?

**If focus is not kept clear:** the bar stands above the content and takes its own room,
with the same look.

**Result (2026-12-27): pass.** Versions: WebKitGTK 2.54.6, a debug build with the
`e2e` feature, KWin's virtual output off the screen, a window of 1280×800 at scale 1. The
page was made in the running app through WebKitWebDriver; nothing of it is in the app.

**Focus.** A full-height scroller, a fixed bar over its upper 56 px, and 64 px of top
padding. Each case was tried with 40 px rows and with 222 px cards.

| Case | With `scroll-padding-top: 64px` | Without |
|---|---|---|
| Shift+Tab through 60 rows and 120 cards, upwards | never under the bar | under it in 11 of 59 and 70 of 119 steps |
| Shift+Tab or `focus()` onto one partly or wholly behind the bar | brought clear | stays covered |
| `scrollIntoView` with `start`, or with `nearest` from above | stops below the bar | stops behind it |

WebKit centres what was out of sight, and puts what was partly hidden just at the padding.
The padding has to be more than the bar's lower edge by at least the focus ring and its
offset (4 px, 5 px in controller mode); 8 px was used. So the bar floats.

**Scrolling.** 400 cards with pictures, scrolled by 24 px in each of 240 frames, five passes
of each arrangement. The median frame took 16 or 17 ms in all of them.

| The picture under the wash | Frames over 25 ms, of 1200 | Longest frame |
|---|---|---|
| none | 0 | 18 ms |
| in the page, scrolling with it | 0 | 18 ms |
| behind the scroller, staying still | 6, five of them in one pass | 51 ms |

So the layer has no steady cost here. The still one was now and then late, for a reason not
found, and the picture therefore scrolls with the page
([`DESIGN.md`](../DESIGN.md#using-colour)).

**The bars as built** were tried the same way on the same day, with Tab and Shift+Tab over Home,
Browse and Settings: 341 steps, none closer to the bars than 73 px, and a card 20 to 330 px behind
them was brought clear by `focus()` each time.

**Not shown by this trial:** how fast it is on real hardware. An off-screen output has no
display to keep pace with, and WebKit does not tell whether a GPU drew the frames. Not tried:
a Steam Deck, pictures decoded while scrolling, scrolling by wheel or touch.

## S25. Caching of `moonreel-img`

Pictures reach the page through the scheme `moonreel-img://`, answered by the host
([03](03-architecture.md#images)). Does WebKitGTK keep such an answer when its headers say
so, or does it ask the host again for every picture on every screen?

**Way:** serve a test picture with `Cache-Control: max-age=31536000, immutable`, and count
what the host is asked for: when the same address is shown a second time on one page, after
going to another route and back, and after a reload.

**Pass:** one request for an address while the app runs.

**If it asks again each time:** the host answers from memory for what was served lately,
and the cost of one such answer is measured and given a limit
([15](15-testing.md#performance-checks)).

**Result (2026-12-30): closed.** Passed. The host needs no memory of its own.

WebKitGTK 2.54.6, in a small program that answers a scheme of its own and counts what it is
asked for.

| Shown again | Asked again |
|---|---|
| On the same page: while the first is still seen, after it was taken away, after 400 and after 3,000 other pictures | No, whatever the header says, none included |
| After a reload of the page | Yes, all but the last one, also with `max-age` |
| After going to another document | With `no-cache` yes, with `max-age` or without a header no |

The routes of Moonreel are one document, so an address is asked for once while the app runs.
What is kept is in memory only: the answers of a custom scheme are not written to disk, and
the next start asks again. Not run on a Steam Deck.

## S26. The redirect MyAnimeList accepts

Which redirect can a client be registered with at MyAnimeList: a custom scheme
(`moonreel://auth/mal`, [S11](#s11-myanimelist-sign-in)), a
loopback address with any port, or one with a fixed port only?

**Way:** read MyAnimeList's current documentation of its API and the form that registers
a client. Registering a client is done by a person.

**If a custom scheme is refused:** a loopback redirect
(`http://127.0.0.1:<port>/callback`): the host listens for one request during the sign-in,
with the same `state` check, and stops. If the port must be registered, it is a fixed one.

**Result (2026-12-30), by reading: both, exactly as registered.** The documentation wants the
address to equal a registered one, and several may be registered. So the port is a fixed one,
24873. A published client for Android signs in with a custom scheme, so that is accepted too.
Both are used ([08](08-metadata-and-trackers.md#sign-in-flow-in-the-app)).

## S27. View transitions in the Linux WebView

Does WebKitGTK run same-document view transitions (`document.startViewTransition`) at
all, and smoothly: a cross-fade between two routes, and a poster that grows into the
header of a show page?

**Way:** first on the build machine, in a debug build, with the frame times of 20
transitions each. Then the same on a Steam Deck, which is where a slow one would show.

**Pass:** no frame over 25 ms during a transition, and nothing drawn in the wrong place
when a transition is cut short by the next one.

**If it fails, or only on the Deck:** routes cross-fade by opacity alone, which
[`DESIGN.md`](../DESIGN.md#motion--micro-interaction) allows already, and nothing grows
from one screen into the next.

### Result: 2026-12-30, tried on the build machine; not smooth enough

WebKitGTK 2.54 in a window of 1280×800 under `gamescope` at 60 Hz, with a development build of the
page and the mock host, on a desktop graphics card (Radeon RX 9070):

| What ran, 20 times each | Frames | Over 25 ms | Longest |
|---|---|---|---|
| Nothing, for a second | 61 | 0 | 17 ms |
| A change of route, nothing animated | 446 | 12 | 56 ms |
| The same as a cross-fade by view transition | 383 | 21 | 63 ms |
| A poster growing into the show page and back | 424 | 21 | 71 ms |

The API is there, and a transition cut short by the next one ends cleanly. But each one holds a
frame while the page is captured, on top of the work of drawing the new screen, and it fails the
limit on a machine far faster than a Steam Deck. So a new screen fades in by opacity alone, and
nothing grows from one screen into the next. A Deck was not tried, and need not be for this.
