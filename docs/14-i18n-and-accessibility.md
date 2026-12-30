# 14. Translations, input and accessibility

## Translations

Decision [D14](17-decisions.md): every user-visible string is translatable from the first
commit. English ships first.

### Where strings live

```
src/locales/
  languages.json            registry: tag, own name, English name, completeness
  en/
    common.json             buttons, units, generic words, and the host's texts (host.*)
    nav.json  home.json  browse.json  search.json  show.json  people.json  schedule.json  player.json
    library.json            My List
    local.json              My Library: folders, scans, matching
    history.json  stats.json  profile.json  settings.json  setup.json  notices.json  a11y.json
    errors.json             one entry per error code in 10-errors-and-recovery.md
    _notes.json             translator notes; no text of the app
  <tag>/…                   same files, same keys
```

- Library: i18next with react-i18next. One namespace per file. Before anything is drawn, those
  are loaded that the parts outside every screen need, such as the bar, the errors and the player
  (`START_WORDS` in `src/app/i18n.ts`). A screen names the others it needs (`src/app/screens.ts`)
  and is drawn once they are there: a part that waits for its words later takes the screen it is
  on away for a moment, with the focus. A test compares both lists with what the code asks for.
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
| Plurals use i18next plural suffixes, never string building | `show.episode_count_one`, `show.episode_count_other` (and the forms each language needs) |
| No sentence is assembled from fragments | One key for "Episode {{episode}}, {{minutes}} min left", not three |
| No text in images or icons | |
| Units, dates, times and numbers are formatted with `Intl` in the active locale | `Intl.RelativeTimeFormat` for "in 2 days" |
| Each key that is not obvious has a translator note in `en/_notes.json` | `"player.skip.intro": "Button over the video, max ~14 characters"` |
| Show titles, episode numbers, file names and anything else from AniList or from the disk are data, never translated | |

### Rust never produces user text

Rust returns error codes and parameters ([10](10-errors-and-recovery.md)). Toasts started
by the host carry a code (`moonreel://notify/toast`). The only English text Rust produces
is `detail` in errors and log lines.

### Strings used outside the page

OS notifications, native dialog titles, mpv's `show-text` hints and chapter names and the
episode's line in the OS media controls are created by Rust, sometimes while the page is
not loaded. On start and on every language change the page sends the host a small map of
those strings (`app_set_host_strings(map)`); the host keeps it in memory and in the
setting `ui.host_strings`, so it is available before the page loads next time. The keys
are the `host.*` entries in `common.json`: `host.dialog.*`, `host.media.episode`,
`host.mpv.*` and `host.notify.*`.

Their placeholders have the plain form `{{name}}` and nothing else: no format, no plural
forms, no nesting. Rust replaces them in one pass, so a value that looks like a placeholder
stays as it is, and a name the host does not know stays visible. Until a page has sent its
strings once, the host shows no text of this kind, with one exception: the two desktop
notifications (a new file in the library, an episode that airs) fall back to English.

### Choosing the language

1. `ui.language` if set to a tag.
2. Otherwise the OS locale: exact tag, then its base language, if a listed translation
   exists.
3. Otherwise `en`.

Switching applies at once without a restart. The picker lists every language of
`languages.json`; English is the only one today. A development build also offers the
pseudo-locale `en-XA`. Hiding languages below 90 % completeness is not built.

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

Copy `en/`, translate, add the entry to `languages.json`, run `npm run i18n:check`, open
a pull request. There is no `CONTRIBUTING.md` yet that says so. Machine-translated submissions are accepted only if the submitter reads the
language and has reviewed them.

## Input modes

Moonreel tracks one current input mode, kept as `data-input` on the root element. The
page tells pointer and keyboard apart from its own events. A gamepad is seen only by the
host, which sends its buttons as `moonreel://input/gamepad`; the first of them puts the
page into controller mode.

| Mode | Entered when | Effect |
|---|---|---|
| `pointer` | The pointer moves more than 4 px, or a press | Hover states on; a focus ring only where the keyboard reached a control |
| `keyboard` | Any key except a modifier alone | Focus ring always visible |
| `controller` | Any gamepad button, or a stick past its dead zone | [Controller mode](02-screens-and-flows.md#controller-mode): larger controls, the hint bar |

`ui.controller_mode`: `on` pins controller mode, so that pointer and keys no longer
leave it; `off` ignores gamepads, in the host and in the page; `auto` (default) follows
the input, and starts in controller mode in Steam's Gaming Mode.

**Focus rule.** A gamepad event reaches the page only while Moonreel's own window has the
focus. Otherwise a controller used for a game in another window would drive Moonreel
behind it.

**Controller remote.** One exception, because an external player's window takes the
focus and mpv does not read gamepads by itself. While a session runs in external mpv,
Moonreel's window is not in front and `ui.controller_remote` allows it, the host turns
buttons straight into player commands:

| Button | Command |
|---|---|
| A | Play or pause |
| Start | Pause |
| Left, right | Seek ∓`playback.seek_small` |
| LT, RT | Seek ∓`playback.seek_large` |
| Up, down | Volume ±5 |
| Left stick click | Mute on or off |
| B | Stop, and Moonreel's window comes to the front |

`ui.controller_remote` is `auto` by default: on in Steam's Gaming Mode, where one app is
in front at a time, and off on a desktop.

Gamepads are read by the host with the `gilrs` crate, not by the WebView's Gamepad API,
so that it does not depend on the WebView or on which page has the focus. The host sends
presses and releases. The D-pad and the left stick give up, down, left and right, the
right stick's vertical axis gives scrolling, each with a dead zone of 0.5. A held
direction, trigger or scroll repeats after 400 ms, then every 110 ms.

## Spatial navigation

One set of rules moves the focus for a controller's directions and for the arrow keys. It is in
`src/nav/spatial.ts`: a pure choice among rectangles, which is unit-tested without a browser
layout, and the part that reads the rectangles from the page. Nothing registers itself: every
control is a real, focusable element, and the page marks what belongs together.

### Groups

A group is the screen itself (`main`), anything with `data-nav-group`, a tab list and a radio
group. A direction looks inside the group of the focused element first and then in the one around
it, where each other group counts as one thing.

- **A row** (`data-nav-group="row"`: the top bar, the billboard, each row of cards, a line of
  filters, the player bar) keeps Left and Right to itself. Up and Down leave it.
- **Each group remembers** the element it was left at, and is entered there again. The first time
  it is entered at its current item, else at what lies nearest. A tab list, a radio group and a row
  of cards are entered at the one of them that Tab stops at too.
- **While something is open** (a dialog, a menu, a list box, a popover, the on-screen keyboard),
  only what is inside the topmost one counts.

### Choosing the next element

Given the focused rectangle `F` and a direction:

1. Candidates are the visible, enabled controls of the group (links, buttons, fields, anything
   with a tab stop, and in a menu, a tab list or a row of cards all of its members) and the groups
   in it, whose centre lies beyond `F`'s edge in that direction.
2. Score each: `distance along the direction + 2 × distance across it`, with the
   across-distance counted as zero when the two rectangles overlap on that axis.
3. The lowest score wins. Ties go to the earlier element in the page.
4. Left and Right keep to the line: what does not overlap `F` on the other axis is no candidate.
5. Up and Down jump over nothing: what lies wholly before the one chosen comes first, however far
   to the side it is. The title of a row that leads to its whole list is the exception. It gets the
   focus only from what stands right above or below it, or every step down would take two.
6. No candidate, or one more than half a view away: the content scrolls by half of what is seen of
   it, so that a long text can be read. In a dialog that is the text above its buttons.
7. Nothing to scroll either: the focused element gives way by 4 px and comes back
   ([`DESIGN.md`](../DESIGN.md#motion--micro-interaction)). Not while the direction is held, and not
   with reduced motion. There is no wrap-around.

With nothing focused, or a focus outside what counts, the first control of the screen or of the
open layer gets it. If the content was scrolled away from the focused element, the next one is
looked for from the edge of what is seen. All positions are read once for each move.

### Arrow keys

The arrow keys move the focus by the same rules wherever the focused control has no use of its own
for them (`src/nav/keys.ts`). They keep their meaning

- in a menu, a list box, a tab list, a radio group and on a slider;
- on a field that steps by them, such as a date or a number;
- Left and Right in a text field, where they move the caret. Up and Down leave a field of one line;
- on the watch screen, where they seek and change the volume;
- with a modifier.

So a pair of choices such as Grid and List is left with Tab. A controller has no Tab: its directions
go to the control only in a menu or a list box, and Left and Right on a slider; everywhere else they
move the focus, also out of a radio group.

### Other rules

- **Back** (Escape, controller B, the mouse's back button): close the topmost layer; else
  leave a text field; else, on a page of the top bar, move focus to its item there, or to the
  menu that holds it; else go back in history. In the setup it is the step before.
- Opening a dialog or a menu moves focus into it and holds it there; closing it gives the
  focus back to what opened it. This is Base UI's doing, in the shared primitives. A menu
  item that leads to another screen leaves the focus to that screen.
- On a change of screen, focus goes to the screen's `h1`. Where a screen only swaps a
  page on itself, as the settings do, focus goes to the heading of the opened page.
- What gets the focus is scrolled into view, and never under the top bar: the content's
  `scroll-padding-top` is as high as what lies over it, and its `scroll-padding-bottom` as
  high as the mini player. A card that a key brought the
  focus to keeps the room of about one poster card around it; a card that is taller than
  what is seen of the screen is scrolled to the middle, so that it is seen whole.

### Not built

- **Virtual lists** keep to what is drawn: a row that is not rendered cannot be reached
  by a direction until scrolling has drawn it. At least one row more than is seen is drawn.

### Controller mapping

Names follow the Xbox layout and mean the place of the button: what is A here is B on a Nintendo
controller and the cross on a PlayStation one. The hint bar draws what is printed on the controller
in use (`src/components/PadGlyph.tsx`), which the host tells by the maker's USB number; a maker it
does not know counts as Xbox. Before a controller was used, it is the Steam Deck in Gaming Mode and
Xbox elsewhere. `ui.gamepad_glyphs` names one kind for good.

| Button | Browsing | On the watch screen |
|---|---|---|
| D-pad, left stick | Move focus | Left and right: seek ∓`playback.seek_small`. Up and down: volume ±5, and sound on if it was muted |
| A | Activate what has the focus; on a text field, open the on-screen keyboard | Play or pause |
| B | Close the on-screen keyboard; else Back, by the rules above | Leave full screen; else back |
| X | Open the [list editor](02-screens-and-flows.md#list-editor) of the show in focus | Skip the offered segment; else subtitles on or off |
| Y | Open the search. Nothing while a dialog or a menu is open | Move among the controls and what is beside the picture, as when browsing, until B |
| LB, RB | Previous, next page of the top bar, around the ends. Only on one of those pages | As when browsing, which does nothing there |
| LT, RT | Scroll up, down by 360 px what is around the focus | Seek ∓`playback.seek_large` |
| Right stick | Scroll by 180 px, without moving focus | As when browsing |
| Start (Menu) | Close the on-screen keyboard; else open the menu of the card or line in focus; else the settings | Pause |
| Select (View) | Show or hide the hint bar | Full screen on or off |
| Left stick click | To the controls of the now-playing bar or the mini player, and back | Mute on or off |

On the watch screen the player column holds while no dialog, menu or on-screen keyboard
is open and Y was not pressed; else the browsing column applies. After the last episode there is
nothing to steer, and it applies too.

X, Y, LB, RB, Start and the left stick click do nothing under a dialog or a menu. An element says
itself what it offers: `data-show` names its show and `data-nav-menu` marks what has a menu
(`src/nav/actions.ts`). The hint bar reads the same marks.

Not built: holding LB
or RB for the previous or next episode, and seeking that speeds up while a trigger is
held.

### On-screen keyboard

In controller mode, pressing A on a text field opens Moonreel's own keyboard at the
bottom of the window, over everything else. Focus is held inside it, and starts at Q. For a field
in a dialog it is part of that dialog, which holds the focus too.

```
  [ frieren                                        Close ]
   q w e r t y u i o p   7 8 9
   a s d f g h j k l '   4 5 6
   z x c v b n m , . -   1 2 3
   [ Shift ]  [     Space     ]  [ Backspace ]  [ 0 ]  [ Done ]
```

- The directions move between the keys and A presses the focused one. Shift holds for one
  letter. Every key writes into the field at once, so a field that filters while it is typed
  does so here too.
- Done and Close, and B and Start on the controller, close it. Each puts the focus back
  into the field. Nothing is undone: what was typed stays.
- A physical keyboard keeps working while it is open.
- While it is open the hint bar is hidden.

Not built: a layout of its own for each language (the Latin layout above is in the code),
buttons of the controller for backspace, space and moving the caret, and a keyboard that
fits a small window at a large text size.

## Keyboard shortcuts

All shortcuts work in keyboard and pointer modes. They are not remappable.
While an input method composes text, the keys belong to it and no shortcut acts.
In the first-run setup only `F11`, `Ctrl+Q` and Back act, and Back
is that of the step ([02](02-screens-and-flows.md#first-run-setup)).

**Everywhere** (`src/app/useShortcuts.ts`)

| Key | Action |
|---|---|
| `Tab`, `Shift+Tab` | Next, previous control |
| The arrow keys | The next control that way ([Arrow keys](#arrow-keys)) |
| `Enter`, `Space` | Activate |
| `Escape` | Back (rules above) |
| `Ctrl+K`, or `/` outside a text field | Open the search |
| `Up`, `Down` in the search | The result before or after, and back into the field |
| `Ctrl+1` … `Ctrl+6` | Home, My Library, Browse, Schedule, My List, History. By the physical digit key, whatever the layout writes there, and by the numeric keypad |
| `Ctrl+Tab`, `Ctrl+Shift+Tab` | Next, previous list or collection on My List |
| `Ctrl+,` | Settings |
| `Alt+Left`, `Alt+Right`, the mouse's back and forward buttons | History back, forward. The keys not while a text field has focus: there, Alt and the arrows move the caret. Under an open dialog or menu, back closes it and forward does nothing |
| `Left`, `Right`, `Home`, `End` on a card of a row | The card before or after it, the first, the last |
| `I` on a card of Home | Its preview, which then has the focus; the quick view where there are no previews |
| `Menu`, `Shift+F10` on a card | Its menu |
| `F11` | Full screen |
| `Ctrl+Q` | Quit. What was typed into a setting is written first |

While a dialog or a menu is open, only `Ctrl+Q`, `F11` and Back act.

**Watch screen** (`src/screens/watch/useWatchShortcuts.ts`; the in-window player, with
keys as VLC has them). `F1` or `?` shows this list in the app.

| Key | Action |
|---|---|
| `Space` | Play or pause |
| `Left`, `Right` | Seek ∓`playback.seek_small` |
| `Shift+Left`, `Shift+Right` | Seek ∓3 s |
| `Alt+Left`, `Alt+Right` | Seek ∓`playback.seek_large` |
| `Ctrl+Left`, `Ctrl+Right` | Seek ∓1 min |
| `Ctrl+Alt+Left`, `Ctrl+Alt+Right` | Seek ∓5 min |
| `Up`, `Down`, also with `Ctrl` | Volume ±5 |
| `M` | Mute on or off |
| `F`, `F11` | Full screen |
| `Escape` | Leave full screen; else leave the watch screen |
| `S` | Stop |
| `Shift+S` | Screenshot |
| `V` | Next subtitle track, after the last one none; without tracks, subtitles on or off |
| `Shift+V` | Subtitles on or off |
| `B` | Next audio track |
| `G`, `H` | Subtitle delay ∓50 ms |
| `J`, `K` | Audio delay ∓50 ms |
| `[`, `]` | Speed ∓0.1 |
| `-`, `+` | Speed ∓0.25 |
| `=` | Speed 1× |
| `N`, `P` | Next, previous episode |
| `Shift+N` or `Page Up`, `Shift+P` or `Page Down` | Next, previous chapter |
| `E`, `Shift+E` | One frame forward, back |
| `L` | Repeat the file on or off |
| `A` | Next aspect ratio: auto, 16:9, 4:3, 21:9, 1:1 |
| `Z`, `Shift+Z` | Next zoom step (100, 110, 125, 150 %); back to 100 % |
| `D` | Deinterlace on or off |
| `T` | Show the time |
| `Ctrl+I`, `Ctrl+J` | Statistics of the file |
| `F1`, `?` | The list of shortcuts |

Speed stays between 0.25× and 4×. While a text field has focus, or a dialog or menu is
open, none of these acts; a slider that has the focus keeps the plain arrows and nothing else.
`Alt+Left` and `Alt+Right` seek here and do not go through the
history.

There is no key for skipping an offered segment on the watch screen; the button and the
controller's X do it.

External mpv keeps the user's own mpv bindings; Moonreel adds only the three keys in
[09](09-settings.md#players), one of them only during the countdown to the next episode.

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
| Text size | Usable from 90 % to 150 % text scale and at 200 % OS zoom, with no loss of content at 1280×800 | `ui.text_scale` (90 to 150 % in steps of 10); rem units; the manual checks of [15](15-testing.md#release-checklist) |
| Motion | `ui.reduce_motion` (default: follow the OS) sets the fast and base durations to 0 ms and the slow one to 100 ms, and removes the scale of a focused card and the skeleton shimmer | One switch on the root, `data-motion` |
| Timing | Auto-next can be cancelled, lengthened to 30 s, or turned off; the resume prompt's automatic choice is the non-destructive one; a toast with an action stays 10 s, and an error toast stays until it is closed | Settings; `src/components/ui/toasts.ts` |
| Names and roles | Native elements first; every icon button has a translated accessible name (`a11y.json`); posters have `alt` = show title; decorative images have empty `alt` | Lint rule; component tests with axe |
| Structure | One `h1` per screen; landmarks for the top bar (`banner`, with one `nav` around its pages, search and the menu with Settings) and content (`main`); lists are lists | Component tests |
| Status messages | Toasts, the state of the player bar, the hint bar and result counts are announced through polite live regions (`role="status"`); errors through assertive ones (`role="alert"`) | |
| Dialogs | Focus moves in, is trapped, returns to the opener; labelled by their title | Shared `Dialog` primitive |
| Player | Controls are real buttons whose names follow the state ("Pause", "Unmute"); the seek bar is a range input with a text value ("12:04 of 23:40" on the watch screen; the bar speaks it out as minutes and seconds). On the watch screen the controls stay while the video is paused and hide 200 ms after the last pointer move and 1.5 s after a key while it plays. Not built: they hide then even while one of them has the keyboard focus | |
| Subtitles | Size, colour and outline settings; position stays inside the safe area above the controls | [09](09-settings.md#playback) |
| Language | The page's `lang` follows the UI language; show titles in another script are wrapped with their own `lang` | |
| Errors in forms | Named field, plain-language reason, suggestion | [10](10-errors-and-recovery.md) |

Known limits: screen-reader support depends on
WebKitGTK with Orca, which is known to be weak; the in-window video is not
described; external players have their own accessibility.

Manual checks per release are in [15](15-testing.md#release-checklist): keyboard-only
pass, controller-only pass, one screen-reader pass with Orca,
150 % text scale, reduced motion, light theme contrast.
