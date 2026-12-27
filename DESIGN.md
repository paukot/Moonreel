---
version: alpha
name: Moonlit
description: >
  Moonreel's design system. A quiet night-sky interface: blue-black surfaces, one pale
  moon-gold accent, soft corners, cover art as the only strong colour. Built for a mouse,
  a keyboard and a controller on a sofa.
colors:
  canvas: "#0C1018"
  surface-1: "#121722"
  surface-2: "#151B26"
  surface-3: "#182030"
  surface-4: "#1F2A3D"
  selected: "#24304A"
  border: "#263247"
  border-strong: "#3A4A66"
  control-border: "#5B6B88"
  track: "#657695"
  text: "#E6EAF2"
  text-secondary: "#A7B1C4"
  text-muted: "#8B98AE"
  text-disabled: "#5E6A80"
  accent: "#E9D8A6"
  accent-hover: "#F3E6BF"
  accent-pressed: "#D9C68F"
  accent-subtle: "#E9D8A61F"
  on-accent: "#231D0B"
  info: "#8FB4FF"
  success: "#7BD8A8"
  warning: "#F2C063"
  danger: "#FF8A8A"
  on-danger: "#2B0B0B"
  focus: "#E9D8A6"
  scrim: "#05070CB8"
  wash: "#0C1018E6"
  video: "#000000"
  on-video: "#FFFFFF"
  light:
    canvas: "#F5F6F9"
    surface-1: "#EEF0F5"
    surface-2: "#FFFFFF"
    surface-3: "#E9ECF2"
    surface-4: "#FFFFFF"
    selected: "#E3E7F0"
    border: "#D5DAE3"
    border-strong: "#B8C0CE"
    control-border: "#7C8799"
    track: "#848FA1"
    text: "#151A24"
    text-secondary: "#4A5568"
    text-muted: "#5E6A7E"
    text-disabled: "#9AA3B2"
    accent: "#7A5F12"
    accent-hover: "#6A520E"
    accent-pressed: "#5A450B"
    accent-subtle: "#7A5F121E"
    on-accent: "#FFFFFF"
    info: "#1F5FD1"
    success: "#17794A"
    warning: "#8A5A00"
    danger: "#B3261E"
    on-danger: "#FFFFFF"
    focus: "#7A5F12"
    scrim: "#151A2466"
fonts:
  sans: '"Manrope Variable", "Manrope", "Noto Sans", "Segoe UI", "Hiragino Sans", "Yu Gothic UI", "PingFang SC", "Microsoft YaHei", "Noto Sans CJK JP", "Noto Sans CJK SC", system-ui, sans-serif'
typography:
  display:
    fontFamily: Manrope
    fontSize: 32px
    fontWeight: 700
    lineHeight: 40px
    letterSpacing: -0.01em
  title-lg:
    fontFamily: Manrope
    fontSize: 24px
    fontWeight: 700
    lineHeight: 32px
    letterSpacing: -0.01em
  title:
    fontFamily: Manrope
    fontSize: 20px
    fontWeight: 600
    lineHeight: 28px
  heading:
    fontFamily: Manrope
    fontSize: 16px
    fontWeight: 600
    lineHeight: 24px
  body:
    fontFamily: Manrope
    fontSize: 14px
    fontWeight: 500
    lineHeight: 20px
  body-lg:
    fontFamily: Manrope
    fontSize: 16px
    fontWeight: 500
    lineHeight: 24px
  label:
    fontFamily: Manrope
    fontSize: 14px
    fontWeight: 600
    lineHeight: 20px
  caption:
    fontFamily: Manrope
    fontSize: 12px
    fontWeight: 500
    lineHeight: 16px
  numeric:
    fontFamily: Manrope
    fontSize: 14px
    fontWeight: 600
    lineHeight: 20px
    fontFeature: tnum
rounded:
  none: 0px
  sm: 6px
  md: 10px
  lg: 14px
  xl: 20px
  full: 9999px
spacing:
  "0": 0px
  "1": 4px
  "2": 8px
  "3": 12px
  "4": 16px
  "5": 20px
  "6": 24px
  "8": 32px
  "10": 40px
  "12": 48px
  "16": 64px
motion:
  duration-fast: 120ms
  duration-base: 180ms
  duration-slow: 260ms
  duration-shimmer: 1600ms
  easing-standard: cubic-bezier(0.2, 0, 0, 1)
  easing-exit: cubic-bezier(0.4, 0, 1, 1)
  reduced:
    duration-fast: 0ms
    duration-base: 0ms
    duration-slow: 100ms
shadows:
  raised: 0 8px 24px rgb(0 0 0 / 0.45)
  dialog: 0 16px 48px rgb(0 0 0 / 0.55)
  light:
    raised: 0 8px 24px rgb(21 26 36 / 0.12)
    dialog: 0 16px 48px rgb(21 26 36 / 0.18)
controller:
  typography:
    display: { fontSize: 40px, lineHeight: 48px }
    title-lg: { fontSize: 32px, lineHeight: 40px }
    title: { fontSize: 24px, lineHeight: 32px }
    heading: { fontSize: 20px, lineHeight: 28px }
    body-lg: { fontSize: 18px, lineHeight: 28px }
    body: { fontSize: 16px, lineHeight: 24px }
    label: { fontSize: 16px, lineHeight: 24px }
    numeric: { fontSize: 16px, lineHeight: 24px }
    caption: { fontSize: 14px, lineHeight: 20px }
components:
  button-primary:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.on-accent}"
    typography: "{typography.label}"
    rounded: "{rounded.full}"
    padding: 0 16px
    height: 36px
  button-primary-hover:
    backgroundColor: "{colors.accent-hover}"
    textColor: "{colors.on-accent}"
  button-primary-pressed:
    backgroundColor: "{colors.accent-pressed}"
    textColor: "{colors.on-accent}"
  button-secondary:
    backgroundColor: "{colors.surface-3}"
    textColor: "{colors.text}"
    typography: "{typography.label}"
    rounded: "{rounded.full}"
    padding: 0 16px
    height: 36px
  button-secondary-hover:
    backgroundColor: "{colors.selected}"
    textColor: "{colors.text}"
  button-ghost:
    backgroundColor: transparent
    textColor: "{colors.text-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.full}"
    padding: 0 12px
    height: 36px
  button-ghost-hover:
    backgroundColor: "{colors.surface-3}"
    textColor: "{colors.text}"
  button-danger:
    backgroundColor: "{colors.danger}"
    textColor: "{colors.on-danger}"
    typography: "{typography.label}"
    rounded: "{rounded.full}"
    padding: 0 16px
    height: 36px
  button-large:
    typography: "{typography.body-lg}"
    padding: 0 24px
    height: 48px
  icon-button:
    backgroundColor: transparent
    textColor: "{colors.text-secondary}"
    rounded: "{rounded.full}"
    size: 36px
  input:
    backgroundColor: "{colors.surface-1}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.full}"
    padding: 0 16px
    height: 36px
  segmented:
    backgroundColor: "{colors.surface-1}"
    textColor: "{colors.text-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.full}"
    height: 36px
  segmented-current:
    backgroundColor: "{colors.accent-subtle}"
    textColor: "{colors.accent}"
    rounded: "{rounded.full}"
  chip:
    backgroundColor: "{colors.surface-3}"
    textColor: "{colors.text-secondary}"
    typography: "{typography.caption}"
    rounded: "{rounded.full}"
    padding: 0 10px
    height: 24px
  chip-selected:
    backgroundColor: "{colors.accent-subtle}"
    textColor: "{colors.accent}"
  poster-card:
    backgroundColor: transparent
    textColor: "{colors.text}"
    typography: "{typography.label}"
    rounded: "{rounded.lg}"
    width: 148px
  poster-card-large:
    typography: "{typography.body-lg}"
    width: 184px
  episode-row:
    backgroundColor: transparent
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.sm}"
    padding: 0 12px
    height: 44px
  episode-row-hover:
    backgroundColor: "{colors.surface-3}"
    textColor: "{colors.text}"
  dialog:
    backgroundColor: "{colors.surface-4}"
    textColor: "{colors.text}"
    rounded: "{rounded.xl}"
    padding: 24px
    width: 480px
  menu:
    backgroundColor: "{colors.surface-4}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.lg}"
    padding: 4px
  slider:
    backgroundColor: "{colors.track}"
  toast:
    backgroundColor: "{colors.surface-4}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.lg}"
    padding: 12px 16px
  banner:
    backgroundColor: "{colors.surface-2}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.lg}"
    padding: 8px 16px
    height: 40px
  top-bar:
    backgroundColor: "{colors.surface-1}"
    textColor: "{colors.text-secondary}"
    rounded: "{rounded.full}"
    padding: 6px
    height: 48px
  top-bar-item:
    backgroundColor: transparent
    textColor: "{colors.text-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.full}"
    padding: 0 12px
    height: 36px
  top-bar-item-current:
    backgroundColor: "{colors.accent-subtle}"
    textColor: "{colors.accent}"
  tooltip:
    backgroundColor: "{colors.surface-4}"
    textColor: "{colors.text}"
    typography: "{typography.caption}"
    rounded: "{rounded.sm}"
    padding: 4px 8px
---

# Moonlit: Moonreel's design system

This file is the source of truth for how Moonreel looks and speaks. The front matter
holds the tokens; the text below says how to use them. It follows the DESIGN.md format
(an open, alpha specification), so coding agents and the format's tools can read it. How
it turns into code is in [docs/18-design-workflow.md](docs/18-design-workflow.md).

Decision: this direction was chosen over two others
([docs/17-decisions.md](docs/17-decisions.md), D13).

## Overview

Moonreel is used in the evening, often from a sofa, often full screen. The interface
should feel like a dim room with a lit screen in it: calm, dark, and out of the way. The
loud colours belong to the cover art, never to the chrome.

Three ideas hold the system together:

1. **Night, not black.** Surfaces are blue-black, stepping lighter as they come forward.
   Pure black is reserved for the video itself.
2. **One moon.** A single pale gold accent marks the one most important action on a
   view, the current place in navigation, and keyboard or controller focus. If gold is
   everywhere, it means nothing.
3. **Art first.** Posters carry the colour and the personality. Everything around them
   is neutral and quiet.

The dark theme is the default and the reference. The light theme mirrors it token for
token under `colors.light` and is a full citizen: every component must work in both.

**What Moonlit must never look like:** a licensed streaming service. No red on black, no
logo-shaped letterforms from other brands, no hero carousel with an autoplaying trailer,
no copied layouts.

## Colors

### Roles

| Token | Role |
|---|---|
| `canvas` | The window background behind everything |
| `surface-1` | Fixed chrome: the top bar, input wells |
| `surface-2` | Resting cards and panels |
| `surface-3` | Hover on rows and cards; secondary buttons |
| `surface-4` | Raised layers: menus, dialogs, toasts, tooltips |
| `selected` | A selected row or tab that is not the primary action; a secondary button under the pointer, which keeps its shape on every surface |
| `border` | Hairlines between regions. Decorative only |
| `border-strong` | Dividers that need to read as dividers. Still decorative |
| `control-border` | The outline of inputs, checkboxes, switches: the boundary a person needs to see to use the control |
| `track` | The unfilled part of a slider: how far it goes, seen on every surface a slider stands on |
| `text` | Titles and body |
| `text-secondary` | Facts lines, descriptions |
| `text-muted` | Captions, timestamps, placeholders |
| `text-disabled` | Disabled labels only |
| `accent`, `accent-hover`, `accent-pressed` | Primary buttons and their states; current navigation item; progress fill |
| `accent-subtle` | Tinted background behind something current or selected |
| `on-accent` | Text and icons on an accent fill |
| `info` | Links in running text; segment marks on the seek bar; neutral notices |
| `success`, `warning`, `danger` | Status only, always with an icon and words |
| `on-danger` | Text on a danger fill |
| `focus` | The focus ring |
| `scrim` | Dims the page behind a dialog. Never under text: in the light theme it leaves white text at 2.5:1 over a white picture |
| `wash` | The canvas at 90 % over artwork that has text on it. Dark in both themes, so the artwork reads the same in both |
| `video` | Letterbox bars and the player backdrop; the disc behind a control that lies on art or video, at 40 % |
| `on-video` | Icons on that disc, at 90 %, and text on the wash. White in both themes, because what lies under it is never themed |

### Measured contrast

Ratios computed with the WCAG formula and rounded to one decimal. Only the pairs in these
tables may be used for text or for the parts of a control a person must see.
`npm run design:contrast` recomputes every one. "over" names what lies under a
see-through token; it has to be an opaque one. `on` the `wash` `over` `on-video` means
over a white picture, the brightest there can be, so those ratios hold over any picture.

| Pair (dark) | Ratio | Passes |
|---|---|---|
| `text` on `canvas` / `surface-1` / `surface-2` / `surface-3` / `surface-4` / `selected` | 15.8 / 14.9 / 14.3 / 13.5 / 12.0 / 10.9 | AAA |
| `text-secondary` on `canvas` / `surface-1` / `surface-2` / `surface-3` / `surface-4` / `selected` | 8.8 / 8.3 / 8.0 / 7.6 / 6.7 / 6.1 | AA (AAA on the first four) |
| `text-muted` on `canvas` / `surface-1` / `surface-2` / `surface-3` / `surface-4` / `selected` | 6.5 / 6.1 / 5.9 / 5.6 / 4.9 / 4.5 | AA |
| `accent` on `canvas` / `surface-1` / `surface-2` / `surface-3` / `surface-4` / `selected` | 13.5 / 12.7 / 12.2 / 11.5 / 10.2 / 9.3 | AAA |
| `accent` on `accent-subtle` over `canvas` / `surface-1` / `surface-2` / `surface-4` | 10.4 / 9.6 / 9.1 / 7.5 | AAA |
| `on-accent` on `accent` / `accent-hover` / `accent-pressed` | 11.9 / 13.5 / 9.9 | AAA |
| `info` / `success` / `warning` / `danger` on `canvas` | 9.2 / 11.1 / 11.3 / 8.4 | AA or better |
| `info` / `success` / `warning` / `danger` on `surface-2` | 8.3 / 10.1 / 10.3 / 7.6 | AA or better |
| `info` / `success` / `warning` / `danger` on `surface-4` | 7.0 / 8.4 / 8.6 / 6.4 | AA or better |
| `on-danger` on `danger` | 8.0 | AAA |
| `on-video` on `wash` over `on-video` | 14.9 | AAA |
| `text` / `accent` on `wash` over `on-video` | 12.3 / 10.5 | AAA |
| `text-secondary` / `text-muted` on `wash` over `on-video` | 6.9 / 5.1 | AA |
| `control-border` on `canvas` / `surface-1` / `surface-2` | 3.5 / 3.3 / 3.2 | 3:1 for control boundaries |
| `track` on `canvas` / `surface-2` / `surface-4` | 4.2 / 3.8 / 3.1 | 3:1 for the parts of a control |
| `border` and `border-strong` on any surface | under 3 | Decorative only; never the sole boundary of a control |

| Pair (light) | Ratio | Passes |
|---|---|---|
| `text` on `canvas` / `surface-1` / `surface-2` / `surface-3` / `surface-4` / `selected` | 16.1 / 15.3 / 17.4 / 14.7 / 17.4 / 14.1 | AAA |
| `text-secondary` on `canvas` / `surface-1` / `surface-2` / `surface-3` / `surface-4` / `selected` | 7.0 / 6.6 / 7.5 / 6.4 / 7.5 / 6.1 | AA |
| `text-muted` on `canvas` / `surface-1` / `surface-2` / `surface-3` / `surface-4` | 5.1 / 4.8 / 5.5 / 4.6 / 5.5 | AA |
| `accent` on `canvas` / `surface-1` / `surface-2` / `surface-3` / `surface-4` / `selected` | 5.6 / 5.3 / 6.0 / 5.1 / 6.0 / 4.9 | AA |
| `accent` on `accent-subtle` over `canvas` / `surface-1` / `surface-2` / `surface-4` | 4.8 / 4.5 / 5.1 / 5.1 | AA |
| `on-accent` on `accent` / `accent-hover` / `accent-pressed` | 6.0 / 7.4 / 9.2 | AA |
| `info` / `success` / `warning` / `danger` on `canvas` | 5.4 / 5.0 / 5.5 / 6.0 | AA |
| `info` / `success` / `warning` / `danger` on `surface-2` | 5.8 / 5.4 / 5.9 / 6.5 | AA |
| `info` / `success` / `warning` / `danger` on `surface-4` | 5.8 / 5.4 / 5.9 / 6.5 | AA |
| `on-danger` on `danger` | 6.5 | AA |
| `on-video` on `wash` over `on-video` | 14.9 | AAA |
| `control-border` on `canvas` / `surface-1` / `surface-2` | 3.4 / 3.2 / 3.6 | 3:1 for control boundaries |
| `track` on `canvas` / `surface-2` / `surface-4` | 3.0 / 3.3 / 3.3 | 3:1 for the parts of a control |
| `border` and `border-strong` on any surface | under 3 | Decorative only; never the sole boundary of a control |

`text-disabled` is exempt from contrast rules, so it may only ever label something that
is truly disabled.

When a token changes, recompute this table. A change that drops a pair below its level
is not allowed.

### Using colour

- One primary (gold) button per view. A second important action is `button-secondary`.
- Status colours never appear without an icon and text.
- Text over artwork stands on the `wash` at its full strength, and is `on-video` in both
  themes. The dark theme's `text`, `text-secondary`, `text-muted` and `accent` pass on the
  wash as well; the light theme's text colours do not. A fade into `canvas` may begin below
  the text, never under it. The picture is part of the page: it scrolls with it, and never
  moves by itself.
- On the wash, the focus ring and any progress fill are `on-video`, in both themes: the
  light theme's `focus` and `accent` stay under 3:1 there.
- Cover-art colour (AniList's `color` field) may tint a poster's loading placeholder and
  nothing else.

## Typography

**Manrope** for everything, bundled with the app (SIL Open Font License), weights 500,
600 and 700. No second typeface. The fallback stack for scripts Manrope lacks is
`fonts.sans` in the front matter; it starts with `Manrope Variable`, the name the bundled
font file declares.

| Style | Use |
|---|---|
| `display` | Show title on the show page and of the featured show on Home |
| `title-lg` | Screen titles |
| `title` | Rail titles, dialog titles |
| `heading` | Section headings, card titles in list view |
| `body` | Default text |
| `body-lg` | Default text in controller mode; synopsis |
| `label` | Buttons, tabs, poster-card titles |
| `caption` | Facts lines, chips, timestamps |
| `numeric` | Times, counts and progress: tabular figures so digits do not jitter |

Rules:

- Sizes are written in px here and exported as rem (16 px = 1 rem), so the text-scale
  setting scales everything.
- Sentence case everywhere: "Continue watching", not "Continue Watching". No all-caps
  labels.
- Body weight is 500, not 400: Manrope at 400 looks thin on dark backgrounds.
- Lines of running text (synopsis, dialogs) are at most 72 characters wide.
- Titles clamp to two lines on cards and one line in rows, with the full title in a
  tooltip.
- In controller mode every style steps up one size (`controller.typography` in the front
  matter): `caption` → 14 px, `body` → 16 px, `label` → 16 px, `title` → 24 px.

## Layout

- **Grid unit:** 4 px. Use the `spacing` tokens only.
- **Window:** minimum 960×600, designed at 1280×800.
- **Shell:** two solid rounded bars, 48 px tall, float at the top over the content: the
  mark and the pages in one; search, downloads and Settings in the other. The content
  scrolls under them. It has their height as its top padding and as its
  `scroll-padding-top`, with room for a focus ring, so that no focused control lies under
  them. Content padding 24 px (32 px at widths over 1600 px); now-playing bar 64 px; hint
  bar 40 px.
- **Poster cards:** 2:3 images. Width 148 px (184 px in controller mode), 16 px gaps.
  Grids fill the row with as many whole cards as fit and distribute the remainder as
  extra gap, never stretched cards. The first card stands at the left edge and the last at the
  right one; the cards of a last, shorter row stand below those above.
- **Wide cards:** 320×120 px with a poster 80 px wide at the side, for shows that are gone on
  with.
- **Artwork at the top of a screen** reaches the edges of the window and lies behind the
  bars. The text keeps to a column of 672 px on the wash, which thins out to the right of it;
  the lower edge fades into `canvas` in the 32 px before the next section.
- **Show page:** the poster, 148 px wide, with the words beside it on its lower edge, and the buttons
  in a row below both. All of it keeps to the column of 672 px, with a wide picture or without.
- **Rails:** title, with an arrow behind it where it leads to the whole list, 12 px, a single row of cards that scrolls horizontally with a 24 px
  fade at the cut edge. 32 px between rails.
- **Lists:** rows 44 px tall (56 px in controller mode), 12 px inner padding.
- **Settings:** the pages are listed at the left in groups, each under a `caption` in
  `text-muted`; beside the list stands a column of setting groups, at most 768 px wide, 32 px
  apart, so that a heading stands clearly nearer to its own card than to the one above.
- **Dialogs:** 480 px wide (640 px for the two-column conflict dialog and the log viewer),
  centred, at most 80 % of the window height with an inner scroll.
- **Density:** one density. Controller mode is the only size change.
- **Targets:** at least 36×36 px for pointer controls, never below 24×24; 48 px tall in
  controller mode.

## Elevation & Depth

Depth is shown by lighter surfaces, not by heavy shadows.

| Level | Surface | Shadow | Used for |
|---|---|---|---|
| 0 | `canvas` | none | Window |
| 1 | `surface-1`, `surface-2` | none | Chrome, cards |
| 2 | `surface-3` | none | Hover, secondary buttons |
| 3 | `surface-4` | `0 8px 24px rgba(0, 0, 0, 0.45)` | Menus, toasts, tooltips, the mini player |
| 4 | `surface-4` over `scrim` | `0 16px 48px rgba(0, 0, 0, 0.55)` | Dialogs |

The top bar floats on `surface-1` and the banner below it on `surface-2`; both have the
shadow of level 3.

In the light theme the shadows are `0 8px 24px rgba(21, 26, 36, 0.12)` and
`0 16px 48px rgba(21, 26, 36, 0.18)`, and raised layers also get a `border` hairline.
The front matter holds both sets as `shadows`.

No blur effects (`backdrop-filter`) anywhere. They are expensive on a Steam Deck and
break the transparent player region
([docs/05-player.md](docs/05-player.md#player-ui)). A small picture scaled up under the
wash looks soft and is not blur.

## Shapes

- `rounded.full` (a pill) for every control of one line: buttons, icon buttons, fields,
  select triggers, chips and navigation items; also for switches, sliders' thumbs and
  avatar images.
- `rounded.xl` (20 px) for dialogs and the mini player.
- The track of a switch with a few choices is as high as any control, outline included,
  and its corner is half of that height (18 px, 24 px in controller mode, growing with the
  text). So it is a pill on one line and stays whole when the choices wrap.
- `rounded.lg` (14 px) for cards, posters, banners, menus, popovers, toasts and fields of several lines.
- `rounded.md` (10 px) for the items of a menu, whose corners then run alongside the menu's.
- `rounded.sm` (6 px) for small things inside other things: rows of a list, tooltips,
  thumbnails in lists.
- A skeleton has the corners of what it stands for.
- Icons: Lucide, 20 px, the top bar included, 1.75 px stroke, never filled.
  An icon alone always has an accessible name and a tooltip.
- **Focus ring:** 2 px solid `focus` (`on-video` on the wash), offset 2 px from the element,
  following its radius. In controller mode: 3 px, and the focused card scales to 1.04.
- The mark is the drawing of the app icon, a cat on a crescent moon. It appears only in
  the app icon, the empty states and the first-run screen, and at the left end of the top
  bar, at 28 px. It is not a pattern or a background. All of them use the drawing with the
  larger cat, which stays clear when it is small.

## Motion & Micro-interaction

| Token | Use |
|---|---|
| `duration-fast` (120 ms) | Hover, press, focus ring, toggles |
| `duration-base` (180 ms) | Menus, tooltips, toasts, tab changes, card scale on focus |
| `duration-slow` (260 ms) | Dialogs, drawers, the mini player shrinking, route cross-fades |
| `duration-shimmer` (1600 ms) | One pass of the loading shimmer |
| `easing-standard` | Things entering or moving |
| `easing-exit` | Things leaving |

- Motion explains where something came from. It never decorates.
- Animate `opacity` and `transform` only.
- Nothing loops except loading skeletons (a slow 1.6 s shimmer) and the buffering
  spinner.
- With reduced motion: no slides, scales, shimmer or bump; cross-fades of at most 100 ms.
- Player controls fade in 120 ms and out in 260 ms.
- A blocked navigation move (no element in that direction) gives a 4 px "bump" in that
  direction and back.

## Voice & Content Strategy

- Plain words a non-technical person uses. "Player", "episode", "show", "download".
  Never "backend", "resolve", "IPC", "manifest" in the UI; the Engine page may say
  "ani-cli" and "engine".
- Say what happened and what to do next. "Could not reach the source. Check your
  connection." with a Retry button.
- Sentence case. No exclamation marks. No jokes in errors.
- Buttons are verbs: "Play", "Download 21", "Keep mine". Never "OK" where a verb fits.
- Numbers are specific: "12 min left", "3 already downloaded".
- Facts about one thing stand apart by spacing. No dot, bar or other character between
  them.
- "Sub" and "Dub" are accepted terms and stay as they are.
- Never promise what Moonreel does not control: not "always available", not "free".
- Empty states say what goes there and offer one way to fill it.
- The source site is never named.

## Components

Each primitive lives in `src/components/ui/`, each composed component (PosterCard,
EpisodeRow and the like) in `src/components/`. All of them support: both themes, pointer,
keyboard and controller, the states listed, and a controller size.

| Component | Variants | States | Notes |
|---|---|---|---|
| Button | primary, secondary, ghost, danger; md (36 px), large (48 px) | rest, hover, pressed, focus, disabled, loading | Loading keeps the width and swaps the label for a spinner. An icon may lead the label. |
| Icon button | ghost, on-video | as Button | On-video uses white at 90 % on a 40 % black disc |
| Input, search field | one line, several lines | rest, hover, focus, invalid, disabled | A pill; a field of several lines has `rounded.lg`. 1 px `control-border`; focus adds the ring; invalid adds `danger` border, icon and message below. A `text-muted` hint may stand below. The search field lists what was searched before under it, as a menu does; Enter with nothing highlighted searches what was typed |
| Select, menu | | open, item hover, item current, item disabled | Menus are `surface-4`, `rounded.lg`, 4 px padding, items 36 px tall with `rounded.md`. An item may have a `text-secondary` line below that says why it is disabled; it stays readable and the item can still be reached by keyboard and controller |
| Switch, checkbox, radio | | off, on, focus, disabled | On = `accent` fill with `on-accent` mark |
| Slider | plain, seek bar | rest, hover, dragging, focus | 4 px track in `track`, so that its length is seen at any value. Seek bar: the track grows to 6 px on hover; played `accent`, buffered `text-muted`, segments `info` and 2 px taller than the track above and below, so that more than their hue tells them from what was played |
| Tabs | underline (in-page, and the lists of Browse, which have a filter of their own below), segmented (the views of one page, the status lists of the Watchlist, a day filter) | rest, hover, current, focus | Current underline is `accent`, 2 px. Segmented tabs look like the segmented switch |
| Segmented switch | | rest, hover, current, focus | A few short choices side by side in one pill, outlined in `control-border`, the current one on `accent-subtle` inside a 1 px `accent` ring, so that not only colour tells it. Radios, for a choice that sets something, such as Sub and Dub; where the choices change what is shown below, they are tabs |
| Chip, badge | neutral, selected, status | | Status badges: icon plus word |
| Poster card | default, large; with progress bar; with corner badge | rest, hover, focus, loading, missing art | The poster stands alone, without a box around it and its words. Its title has at most two lines, its facts one; a fact that does not fit beside the one before it takes a line of its own rather than be cut, as "New episode" does after a long count. Hover underlines the title. AniList's colour is behind the poster while it loads; missing art shows the title on `surface-3`. A progress bar lies on the poster, 8 px from its edges |
| Wide card | with progress bar | rest, hover, focus, loading, missing art | The poster at the side; title and facts beside it, two lines each at most. Hover raises to `surface-3`; missing art leaves `surface-3` in its place |
| Featured show | with a wide picture, with a poster | loading | Title, at most two lines, with the whole of it in a tooltip, at most two lines about the show, the one primary button of the screen in its large size, a menu button. As tall with a picture as without, and the words stand on its lower edge, so that the button keeps its place when the text and the picture arrive and only the title moves up. A poster stands after the words, and is left out where there is no room for it |
| Episode row | | rest, hover, focus, watched (number in `text-muted`, in `text-secondary` on a ticked row; tick icon), in progress (thin bar under the row), in the download queue (clock), downloading (spinner), downloaded, possibly incomplete (badge), selected (a tick box leads the row) | Whole row is the hit target; its menu button stands beside it |
| List row | one line, two lines | rest, hover, focus, selected | |
| Setting group | with a title, with a sentence for all its rows | | Settings that belong together in one card (`surface-2`, `rounded.lg`), the rows apart by a hairline and without boxes of their own. The title is in `heading` style above it. What holds for every row, such as from when a change counts, is said once under the title and is read with each control |
| Rail | | loading (skeleton cards), scrolled | No scrollbar; arrow buttons appear on pointer hover only, and the edge with more beyond it fades |
| Dialog | | open | Title, body, actions right-aligned with the primary last; Escape closes unless destructive work is in flight. In the download dialog, whose title ends in the show's name, the title has at most two lines, so that a long name leaves the choices their room, and a tooltip holds the whole of it |
| Toast | info, success, warning, danger | | Icon, text, optional single action |
| Banner | info, warning, blocking | | One line, one primary action, at most one secondary text link, optional dismiss. It floats below the top bar, with `rounded.lg` and the shadow of level 3 |
| Tooltip | | | 500 ms delay for pointer; shown immediately on keyboard focus |
| Popover | | open | Controls that do not fit beside their trigger. `surface-4`, level 3 elevation, opens above; Escape closes and returns focus |
| Progress bar, spinner, skeleton | | | On a picture the track of a progress bar is solid `surface-2`, so that the fill is seen whatever lies under it. Skeletons use `surface-3` on `surface-2` |
| Top bar item | | rest, hover, current, focus | Icon and label side by side in a pill; the current page on `accent-subtle`. With little room the bar gives way in this order: the icons of the items, the words of the untested-engine mark, the width of the search field, and last the labels, whose items then show their icon with a tooltip |
| Now-playing bar, mini player | | | Level 3 elevation |
| Player controls | | visible, hidden | White on a bottom `wash` that fades out above them; the only place text sits on video |
| Hint bar | | | Button glyph plus verb, `caption` style, on `surface-1` |
| On-screen keyboard key | letter, wide, action | rest, focus, pressed | 48 px square minimum |
| Empty state | | | The mark, one sentence, one action |

## Do's and Don'ts

**Do**

- Keep gold for the primary action, the current place and focus.
- Let cover art provide the colour.
- Use lighter surfaces for depth.
- Show skeletons in the shape of what is loading.
- Test every screen at 1280×800, at 150 % text scale, in both themes and with a
  controller.
- Take every colour, size, radius, space and duration from the tokens.

**Don't**

- Don't use red as a brand or accent colour, or pure black as a surface.
- Don't put two gold buttons on one view.
- Don't draw glows or patterns on chrome. A slight gradient is allowed on a surface:
  two neighbouring surface tokens of the same hue, no accent colour, no more than one
  step apart, and never behind body text without the contrast pair still passing. Besides
  these there are four: artwork fading into `canvas`, the wash ending above the player
  controls, the cut edge of a row of cards, and the shimmer of a skeleton. Strong,
  multi-colour and other animated gradients stay out.
- Don't use blur.
- Don't put text on an image without the wash.
- Don't rely on hover: everything a hover reveals must also be reachable by focus and by
  a menu.
- Don't use colour alone to show a state.
- Don't write a raw hex value, pixel size or millisecond count in a component.
- Don't add a typeface, an icon set or a corner radius that is not listed here.
