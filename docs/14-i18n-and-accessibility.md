# 14. Translations, input and accessibility

## Translations

Decision [D14](17-decisions.md): every user-visible string is translatable from the first
commit. English ships first.

### Where strings live

```
src/locales/
  languages.json            registry: tag, own name, English name, completeness
  en/
    common.json             buttons, units, generic words
    nav.json  home.json  search.json  show.json  player.json  library.json
    downloads.json  history.json  settings.json  setup.json  engine.json
    trackers.json  notices.json  a11y.json
    errors.json             one entry per error code in 10-errors-and-recovery.md
    _notes.json             translator notes; no text of the app
    keyboard.json           layout of the on-screen keyboard, data and not text
  <tag>/…                   same files, same keys
```

- Library: i18next with react-i18next. One namespace per file, and all of them loaded before
  anything is drawn: they are small files of the app's own, and a part that waits for its words
  later takes the screen it is on away for a moment, with the focus.
  A file arrives with the first string it holds.
- Language tags are BCP 47 (`pl`, `pt-BR`, `zh-CN`).
- `en` is the source. Every other language falls back to `en` per key.

**Error texts.** Each code of the [catalogue](10-errors-and-recovery.md#catalogue) has
`errors.<code>.title`, a short heading, and `errors.<code>.body`, the catalogue's
message. `errors.<code>.action` is added with the screen that draws the button. A code
whose message is "none" has no entry. Each module has `errors.<module>.generic`.

**Toast texts.** A toast carries a code. An error code is looked up in `errors`, any
other code in `notices.json` as `notices.toast.<code>`.

### Key and message rules

| Rule | Example |
|---|---|
| Keys describe the place and purpose, not the English words | `show.header.continue_episode`, not `continue_ep_n` |
| Variables use i18next interpolation | `"Continue Ep {{episode}}"` |
| Plurals use i18next plural suffixes, never string building | `downloads.count_one`, `downloads.count_other` (and the forms each language needs) |
| No sentence is assembled from fragments | One key for "{{count}} episodes need about {{size}}", not three |
| No text in images or icons | |
| Units, dates, times and numbers are formatted with `Intl` in the active locale | `Intl.RelativeTimeFormat` for "in 2 days" |
| Each key that is not obvious has a translator note in `en/_notes.json` | `"player.skip.intro": "Button over the video, max ~14 characters"` |
| Show titles, episode numbers and anything from AniList or the source are data, never translated | |

### Rust never produces user text

Rust returns error codes and parameters ([10](10-errors-and-recovery.md)). Toasts started
by the host carry a code (`moonreel://notify/toast`). The only English text Rust produces
is `detail` in errors and log lines.

### Strings used outside the page

The tray menu, OS notifications, native dialog titles, mpv's `show-text` hints and chapter
names and the episode's line in the OS media controls are created by Rust, sometimes while the page is not loaded. On start and on every language
change the page sends the host a small map of those strings
(`app_set_host_strings(map)`); the host keeps it in memory and in the setting
`ui.host_strings`, so it is available before the page loads next time. The keys are the
`host.*` entries in `common.json`.

Their placeholders have the plain form `{{name}}` and nothing else: no format, no plural
forms, no nesting. Rust replaces them in one pass, so a value that looks like a placeholder
stays as it is, and a name the host does not know stays visible. Until a page has sent its
strings once, the host shows no text of this kind.

### Choosing the language

1. `ui.language` if set to a tag.
2. Otherwise the OS locale: exact tag, then its base language, if a listed translation
   exists.
3. Otherwise `en`.

Switching applies at once without a restart. Only languages at 90 % completeness or more
appear in the picker; a "Show incomplete translations" toggle reveals the rest.

The **title language** (`ui.title_language`) is a separate setting and does not follow
the UI language.

### Tooling

| Command | Does |
|---|---|
| `npm run i18n:check` | Fails if a language has a key `en` lacks (plural keys are compared by their base name, since languages have different plural forms), if placeholders differ from `en`, or if `en` has a key no source file uses. Keys built at run time (`errors.*`, `host.*`) are excepted from the last rule. It only reads; with `--write` it also writes completeness into `languages.json`. Runs in CI. |
| `npm run i18n:pseudo` | Writes `en-XA` into `src/locales/`, which Git ignores: accented, 40 % longer text in brackets. Selectable in development builds (`ui.language` = `en-XA`) to spot hard-coded strings and truncation. |
| Lint rule | `react/jsx-no-literals`: literal text in JSX, and a literal `aria-label`, `title`, `placeholder` or `alt` other than the empty one, is an error outside tests. It does not see a literal put in braces inside one of those four props. |

### Layout for other languages

- Text may be 40 % longer than English. Buttons grow; nothing is sized to English text.
  Poster-card titles clamp to two lines with an ellipsis and a tooltip.
- Fonts: Manrope covers Latin, Cyrillic and Greek. Other scripts fall back to system
  fonts through the font stack in `DESIGN.md`; show titles in Japanese, Chinese or Korean
  rely on that fallback.
- Use CSS logical properties (`margin-inline-start`, Tailwind `ms-*`, `ps-*`) so a
  right-to-left language can be added later. Right-to-left is not tested for 1.0.

### Adding a language

Documented for contributors in `CONTRIBUTING.md` (to be written in P9): copy `en/`,
translate, add the entry to `languages.json`, run `npm run i18n:check`, open a pull
request. Machine-translated submissions are accepted only if the submitter reads the
language and has reviewed them.

## Input modes

Moonreel tracks one current input mode, kept as `data-input` on the root element. The
page tells pointer and keyboard apart from its own events. A gamepad is seen only by the
host, which announces controller mode through `moonreel://input/mode`.

| Mode | Entered when | Effect |
|---|---|---|
| `pointer` | Mouse moves more than 4 px, or a click or touch | Hover states on; focus ring only on keyboard-focusable controls that were reached by keyboard |
| `keyboard` | Any key except modifiers alone | Focus ring always visible |
| `controller` | Any gamepad button, or a stick past its dead zone | [Controller mode](02-screens-and-flows.md#controller-mode) |

`ui.controller_mode = on` pins controller mode; `off` ignores gamepads.

**Focus rule.** Gamepad input is acted on only while Moonreel's own window has focus.
Otherwise a controller used for a game in another window would drive Moonreel behind it.

**Controller remote.** One exception, because an external player's window takes the
focus and mpv does not read gamepads by itself: while a session is running on a
controlled external back end (mpv), that session was started with the controller,
and `ui.controller_remote` allows it, the host keeps reading the gamepad while
Moonreel's window is not in front and maps buttons straight to player commands, using
the Player column of the [mapping](#controller-mapping) (B stops the session and brings
Moonreel's window back). It ends when the session ends or Moonreel's window regains
focus. `ui.controller_remote` is `auto` by default: on in Steam's Gaming Mode, where one
app is in front at a time, and off on a desktop.

Gamepads are read by the host with the `gilrs` crate, not the WebView's Gamepad API,
so behaviour does not depend on the WebView or on the
page having focus rules of its own. The host sends button presses and releases and
stick directions (already turned into up, down, left, right with a 0.5 dead zone) as
`moonreel://input/gamepad` events. Held directions repeat after 400 ms, then every
110 ms.

## Spatial navigation

Used by arrow keys and by the controller. Implemented in `src/nav/` as pure functions
over rectangles, so it can be unit-tested without a browser layout.

### Model

- **Focusable:** any element registered with the nav manager (it also has a tab stop).
- **Section:** a container that groups focusables and has a policy:

  | Policy | Behaviour |
  |---|---|
  | `grid` | Free movement in four directions (poster grids) |
  | `row` | Left and right move inside; up and down leave (top bar, Home rails, tab bars) |
  | `column` | Up and down move inside; left and right leave (lists, settings) |
  | `trap` | Focus cannot leave (dialogs, menus, the on-screen keyboard) |

- Each section remembers its last focused item. Entering a section focuses that item, or
  the item nearest to where focus came from if the section has no memory (or its policy
  says `nearest`, as rails do, so moving down from the third card lands on the card
  below it).

### Choosing the next element

Given the focused rectangle `F` and a direction:

1. Candidates are focusables in the same section whose centre lies beyond `F`'s edge in
   that direction.
2. Score each: `distance along the direction + 2 × distance across it`, with the
   across-distance counted as zero when the two rectangles overlap on that axis.
3. The lowest score wins. Ties go to the earlier element in DOM order.
4. No candidate: ask the parent section, treating the current section's rectangle as `F`.
   No candidate anywhere: do nothing (no wrap-around), with a small "bump" animation
   unless motion is reduced.

### Other rules

- The focused element is scrolled into view with a margin of about one poster card. A wide card
  has the same: one of its own on both sides would not fit a window of 960 px. Where a card with this margin is
  taller than what is seen of the screen, it is scrolled to the middle, so that it is seen whole.
- Virtualised lists must keep the focused item mounted and render at least one row
  beyond the viewport in every direction.
- Opening a layer (dialog, menu, drawer) pushes a trap and focuses its primary control;
  closing it restores focus to the opener.
- **Back** (Escape, controller B, mouse back): close the topmost layer; else leave a text
  field; else go back in history; on a page of the top bar, move focus to
  its item there.
- Disabled controls are skipped but remain reachable by screen readers. A disabled menu item
  is the exception and is not skipped: it may say why it cannot be picked.
- On route change, focus goes to the screen's main heading target, then the first
  focusable on the next directional press. Where a screen only swaps a page on itself, as the
  settings do, focus goes to the heading of the opened page.

### Controller mapping

Names follow the Xbox layout; glyphs follow `ui.gamepad_glyphs`.

| Button | Browsing | Player |
|---|---|---|
| D-pad, left stick | Move focus | Left/right: seek ∓`playback.seek_small`. Up/down: volume. When controls are hidden, the first press only shows them |
| A | Activate | Play/pause (when focus is on the video), else activate |
| B | Back | Close drawer or menu; else leave the player |
| X | Options menu of the focused item | Skip segment when offered; else subtitles on/off |
| Y | Focus the search field | Episode drawer |
| LB / RB | Previous / next tab | Previous / next episode (hold 0.5 s, to avoid accidents) |
| LT / RT | Page up / page down in long lists | Seek ∓`playback.seek_large`; held: repeats, accelerating |
| Right stick | Scroll without moving focus | Unused |
| Start (Menu) | Settings | Pause and show controls |
| Select (View) | Toggle the hint bar | Toggle fullscreen |
| Left stick click | Unused | Mute |

### On-screen keyboard

In controller mode, pressing A on a text field opens Moonreel's own keyboard as a `trap`
section at the bottom of the window.

```
  [ frieren_                                              ]
   q w e r t y u i o p   7 8 9
   a s d f g h j k l '   4 5 6
   z x c v b n m , . -   1 2 3
   [ ⇧ ]  [   space   ]  [ ⌫ ]  [ 0 ]  [ Search ]
```

- A types the focused key; X is backspace; Y is space; Start confirms; B closes without
  confirming; LB/RB move the text cursor.
- Layouts are data files (`src/locales/<tag>/keyboard.json`), so a language can supply
  its own; the fallback is the Latin layout above.
- A physical keyboard keeps working while it is open.
- Used for: search, "jump to episode", filter fields, the token paste field. Settings
  that need long text (custom command, naming template) say "Easier with a keyboard" but
  still work.

## Keyboard shortcuts

All shortcuts work in keyboard and pointer modes. They are not remappable in 1.0.
While an input method composes text, the keys belong to it and no shortcut acts.
In the first-run setup only `F11`, `Ctrl+Q` and Back act, and Back
is that of the step ([02](02-screens-and-flows.md#first-run-setup)).

**Everywhere**

| Key | Action |
|---|---|
| `Tab`, `Shift+Tab` | Next, previous control |
| Arrow keys | Spatial navigation |
| `Enter`, `Space` | Activate |
| `Escape` | Back (rules above) |
| `Ctrl+K` or `/` | Focus search |
| `Ctrl+1` … `Ctrl+5` | Home, Browse, Watchlist, Downloads, History. By the physical digit key, whatever the layout writes there, and by the numeric keypad |
| `Ctrl+Tab`, `Ctrl+Shift+Tab` | Next, previous list on the Watchlist |
| `Ctrl+,` | Settings |
| `Alt+Left`, `Alt+Right` | History back, forward. Not while a text field has focus: there, Alt and the arrows move the caret. Under an open dialog or menu, back closes it and forward does nothing |
| `Shift+F10` or the Menu key | Options menu of the focused item |
| `F11` | Fullscreen window |
| `Ctrl+Q` | Quit (with the downloads prompt if needed) |

**Player** (in-window back end; chosen to match common mpv and web-player habits)

| Key | Action |
|---|---|
| `Space`, `K` | Play/pause |
| `Left`, `Right` | Seek ∓`playback.seek_small` |
| `J`, `L` | Seek ∓`playback.seek_large` |
| `Up`, `Down` | Volume ±5 |
| `M` | Mute |
| `F`, double click | Fullscreen |
| `Escape` | Leave fullscreen; else leave the player |
| `C` | Subtitles on/off |
| `Z`, `X` | Subtitle delay ∓0.1 s |
| `[`, `]` | Speed down, up one step; `Backspace` resets to 1× |
| `S` | Skip the offered segment |
| `N`, `P` | Next, previous episode |
| `E` | Episode drawer |
| `I` | Mini player |
| `0`–`9` | Seek to 0 %–90 % |
| `,`, `.` | Previous, next frame while paused |

While a text field has focus, single-letter shortcuts are off.

External mpv keeps the user's own mpv bindings; Moonreel adds only the three keys in
[09](09-settings.md#players), one of them only during the auto-next countdown.

## Accessibility

Target: **WCAG 2.2 level AA** for everything Moonreel draws. The video itself and
third-party player windows are outside that claim.

| Area | Requirement | How it is met or checked |
|---|---|---|
| Contrast | Text 4.5:1; large text and meaningful graphics 3:1 | Token pairs and their measured ratios are listed in `DESIGN.md`; only those pairs may be used for text |
| Colour alone | Never the only signal | Watched = tick plus dimming; errors = icon plus text; focus = ring, not colour change |
| Focus | Always visible, at least 2 px, 3:1 against neighbours; never hidden under sticky bars | Focus ring token; nav scroll margin; `scroll-padding-top` of the content, as high as what floats over it |
| Keyboard | Everything operable; no traps except modal layers that Escape closes | Shortcut table; spatial nav rules; tested per screen |
| Target size | At least 24×24 px (pointer), 48 px tall in controller mode | Component sizes in `DESIGN.md` |
| Text size | Usable from 90 % to 150 % text scale and at 200 % OS zoom, with no loss of content at 1280×800 | `ui.text_scale`; rem units; checked in the release checklist |
| Motion | `ui.reduce_motion` (default: follow the OS) removes slides, scales and the focus bump; fades stay under 100 ms | A single CSS switch on the root |
| Timing | Auto-next can be cancelled, lengthened to 30 s, or turned off; the resume prompt's automatic choice is the non-destructive one; toasts with actions stay 10 s and are also listed in the sync or downloads views | Settings |
| Names and roles | Native elements first; every icon button has a translated accessible name (`a11y.json`); posters have `alt` = show title; decorative images have empty `alt` | Lint rule; component tests with axe |
| Structure | One `h1` per screen; landmarks for the top bar (`banner`, with one `nav` around its pages, search and Settings) and content (`main`); lists are lists | Component tests |
| Status messages | Toasts, download progress milestones, "Searching…", "3 results" announced through polite live regions; errors through assertive ones | |
| Dialogs | Focus moves in, is trapped, returns to the opener; labelled by their title | Shared `Dialog` primitive |
| Player | Controls are real buttons with names and states ("Pause", "Subtitles, on"); the seek bar is a slider with a text value ("12 minutes 4 seconds of 23 minutes 40 seconds"); controls do not auto-hide while a control has keyboard focus or a screen reader is detected by focus pattern | |
| Subtitles | Size, colour and outline settings; position stays inside the safe area above the controls | [09](09-settings.md#playback) |
| Language | The page's `lang` follows the UI language; show titles in another script are wrapped with their own `lang` | |
| Errors in forms | Named field, plain-language reason, suggestion | [10](10-errors-and-recovery.md) |

Known limits, stated honestly in the README: screen-reader support depends on
WebKitGTK with Orca, which is known to be weak; the in-window video is not
described; external players have their own accessibility.

Manual checks per release are in [15](15-testing.md#release-checklist): keyboard-only
pass, controller-only pass, one screen-reader pass with Orca,
150 % text scale, reduced motion, light theme contrast.
