---
version: alpha
name: Moonlit
description: >
  Moonreel's design system. A quiet night-sky interface in a cinema layout: blue-black
  surfaces, one pale moon-gold accent, square shapes with slightly rounded
  corners, cover art as the only strong colour.
  Built for a mouse, a keyboard and a controller on a sofa.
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
  display-lg:
    fontFamily: Manrope
    fontSize: 56px
    fontWeight: 700
    lineHeight: 1.12
    letterSpacing: -0.02em
  rank:
    fontFamily: Manrope
    fontSize: 120px
    fontWeight: 700
    lineHeight: 0.8
    letterSpacing: -0.05em
fluid:
  display-lg: 28px
rounded:
  none: 0px
  xs: 2px
  sm: 4px
  md: 6px
  lg: 8px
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
breakpoints:
  xs: 640px
  sm: 896px
  md: 1200px
  lg: 1600px
  xl: 2200px
layout:
  bar-height: 56px
  billboard-height: clamp(280px, 56cqh, 720px)
  poster-min: 132px
  poster-max: 232px
  landscape-min: 240px
  landscape-max: 400px
  peek: 0.35
  rank-poster: 0.6
  preview-min: 288px
  card-gap: 16px
  rail-gap: 32px
  rail-title-gap: 12px
  classes:
    xs: { page-padding: 16px, cards: 3, cards-wide: 2 }
    sm: { page-padding: 24px, cards: 5, cards-wide: 3 }
    md: { page-padding: 32px, cards: 6, cards-wide: 4 }
    lg: { page-padding: 48px, cards: 8, cards-wide: 5 }
    xl: { page-padding: 64px, cards: 10, cards-wide: 6 }
z:
  rail: 10
  preview: 20
  bar: 30
  banner: 40
  video: 50
  toast: 60
motion:
  duration-fast: 120ms
  duration-base: 180ms
  duration-slow: 260ms
  duration-preview: 220ms
  delay-preview: 400ms
  scale-preview: 1.35
  scale-press: 0.97
  scale-pop: 0.96
  scale-beat: 1.2
  duration-shimmer: 1600ms
  easing-standard: cubic-bezier(0.2, 0, 0, 1)
  easing-exit: cubic-bezier(0.4, 0, 1, 1)
  reduced:
    duration-fast: 0ms
    duration-base: 0ms
    duration-slow: 100ms
    duration-preview: 100ms
    scale-press: 1
    scale-pop: 1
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
    display-lg: { fontSize: 64px, lineHeight: 1.12 }
    rank: { fontSize: 144px, lineHeight: 0.8 }
  fluid:
    display-lg: 36px
  layout:
    billboard-height: clamp(280px, 44cqh, 720px)
components:
  button-primary:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.on-accent}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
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
    rounded: "{rounded.md}"
    padding: 0 16px
    height: 36px
  button-secondary-hover:
    backgroundColor: "{colors.selected}"
    textColor: "{colors.text}"
  button-ghost:
    backgroundColor: transparent
    textColor: "{colors.text-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
    padding: 0 12px
    height: 36px
  button-ghost-hover:
    backgroundColor: "{colors.surface-3}"
    textColor: "{colors.text}"
  button-danger:
    backgroundColor: "{colors.danger}"
    textColor: "{colors.on-danger}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
    padding: 0 16px
    height: 36px
  button-large:
    typography: "{typography.body-lg}"
    padding: 0 24px
    height: 48px
  icon-button:
    backgroundColor: transparent
    textColor: "{colors.text-secondary}"
    rounded: "{rounded.md}"
    size: 36px
  input:
    backgroundColor: "{colors.surface-1}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: 0 16px
    height: 36px
  segmented:
    backgroundColor: "{colors.surface-1}"
    textColor: "{colors.text-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
    height: 36px
  segmented-current:
    backgroundColor: "{colors.accent-subtle}"
    textColor: "{colors.accent}"
    rounded: "{rounded.sm}"
  chip:
    backgroundColor: "{colors.surface-1}"
    textColor: "{colors.text-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
    padding: 0 24px
    height: 36px
  chip-selected:
    backgroundColor: "{colors.accent-subtle}"
    textColor: "{colors.accent}"
  chip-removable:
    backgroundColor: "{colors.surface-3}"
    textColor: "{colors.text}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
    padding: 0 12px
    height: 36px
  badge:
    backgroundColor: "{colors.surface-4}"
    textColor: "{colors.text}"
    typography: "{typography.caption}"
    rounded: "{rounded.sm}"
    padding: 4px 8px
  avatar:
    backgroundColor: "{colors.surface-3}"
    textColor: "{colors.text-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
    size: 36px
  stat-bar:
    backgroundColor: "{colors.surface-3}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.xs}"
    height: 8px
  poster-card:
    backgroundColor: transparent
    textColor: "{colors.text}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
  poster-card-large:
    typography: "{typography.body-lg}"
  landscape-card:
    backgroundColor: transparent
    textColor: "{colors.text}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
  rank-card:
    backgroundColor: transparent
    textColor: "{colors.text-secondary}"
    typography: "{typography.rank}"
    rounded: "{rounded.md}"
  preview-card:
    backgroundColor: "{colors.surface-4}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: 16px
  billboard:
    backgroundColor: "{colors.wash}"
    textColor: "{colors.on-video}"
    typography: "{typography.display-lg}"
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
    rounded: "{rounded.lg}"
    padding: 24px
    width: 480px
  drawer:
    backgroundColor: "{colors.surface-4}"
    textColor: "{colors.text}"
    rounded: "{rounded.lg}"
    padding: 24px
    width: 384px
  calendar-cell:
    backgroundColor: "{colors.surface-2}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: 12px
  calendar-cell-today:
    backgroundColor: "{colors.accent-subtle}"
    textColor: "{colors.text}"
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
    rounded: "{rounded.md}"
    padding: 12px 16px
  banner:
    backgroundColor: "{colors.surface-2}"
    textColor: "{colors.text}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: 8px 16px
    height: 40px
  top-bar:
    backgroundColor: "{colors.surface-1}"
    textColor: "{colors.text-secondary}"
    rounded: "{rounded.none}"
    padding: 4px 16px
    height: 56px
  top-bar-item:
    backgroundColor: transparent
    textColor: "{colors.text-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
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

What begins with *Planned.* is decided here and is on no screen yet;
[docs/02](docs/02-screens-and-flows.md) says what the screens have today. The change that
brings it to a screen removes the mark. Until then a component may stand in the gallery of
development builds alone.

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

**A cinema layout with its own face.** How Moonreel is browsed is what people know from
streaming services: a billboard, rows of cards, a preview of a card, a title page with tabs,
and a bar that is clear over artwork. These are ways of working, and they are borrowed. How
it looks is not: the night surfaces, the gold accent, Manrope and the cat on the moon are
Moonreel's own.

**Never copied from a licensed streaming service:** red on black, its letterforms, its
sounds, its artwork, the names of its features, and its habit of playing trailers by itself.
Beside any of them, Moonreel must be told apart at a glance.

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
| `text` on `accent-subtle` over `canvas` / `surface-1` / `surface-2` / `surface-4` | 12.2 / 11.2 / 10.7 / 8.8 | AAA |
| `text-secondary` on `accent-subtle` over `canvas` / `surface-1` / `surface-2` / `surface-4` | 6.8 / 6.3 / 6.0 / 4.9 | AA |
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
| `text` on `accent-subtle` over `canvas` / `surface-1` / `surface-2` / `surface-4` | 13.7 / 13.1 / 14.8 / 14.8 | AAA |
| `text-secondary` on `accent-subtle` over `canvas` / `surface-1` / `surface-2` / `surface-4` | 5.9 / 5.6 / 6.4 / 6.4 | AA |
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
- The one gold button of Home is the billboard's. The buttons on a preview card
  are the `on-video` kind and lie on the wash over its picture, in both themes: on
  `surface-4` they would not be seen in the light theme.
- On `accent-subtle` stand `accent`, `text` and `text-secondary`, over the surfaces the table
  names. `text-muted` does not pass there. Nothing with that tint stands on `surface-3`.
- An amount is drawn in `text-secondary` on `surface-3`. Gold sets one of them apart, and a
  word beside it says why.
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
| `display-lg` | The title on the billboard. It grows with the content, from 28 px (`fluid` in the front matter) at the first breakpoint to 56 px at the last; from 36 to 64 px in controller mode |
| `display` | Show title on the show page |
| `title-lg` | Screen titles |
| `title` | Rail titles, dialog titles |
| `heading` | Section headings, card titles in list view |
| `body` | Default text |
| `body-lg` | Default text in controller mode; synopsis |
| `label` | Buttons, tabs, poster-card titles |
| `caption` | Facts lines, chips, timestamps |
| `numeric` | Times, counts and progress: tabular figures so digits do not jitter |
| `rank` | The numeral beside a card in a top 10, in `text-secondary`: filled, never drawn as an outline |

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

- **Grid unit:** 4 px. Use the `spacing` tokens, and the `layout` tokens for the page and its
  cards.
- **Window:** minimum 640×480, designed at 1280×800.
- **Density:** one density. Controller mode is the only other size of a control.
- **Targets:** at least 36×36 px for pointer controls, 28 px tall for the items of a menu,
  never below 24×24; 48 px tall in controller mode.

### Layout classes

There are five, by the width of the app in rem. The bar, the page padding, the settings and the
number of cards in a row or a grid go by them; which grids do is said
[below](#cards-in-rows-and-grids).

| Class | Content from | Page padding | Posters in a row | Landscape cards in a row |
|---|---|---|---|---|
| `xs` | the least window (640 px) | 16 px | 3 | 2 |
| `sm` | 896 px | 24 px | 5 | 3 |
| `md` | 1200 px | 32 px | 6 | 4 |
| `lg` | 1600 px | 48 px | 8 | 5 |
| `xl` | 2200 px | 64 px | 10 | 6 |

- The widths are exported in rem and asked for by container queries on the content
  (`@md:`). So a larger text size moves the page to a smaller class, as a narrower window
  does. A viewport query (`md:`) does not follow the text size: do not use one for a layout.
- `xs` has no lower limit: with large text the content can be narrower than its 640 px.
- An element inside the content gets the padding and the counts of its class from the utility
  `layout-classes`, as `--page-padding`, `--cards` and `--cards-wide`.
- The names are for these queries only, never for a width: `max-w-md` would be 1200 px.

### Cards in rows and grids

- Cards share the width there is, and stand 16 px apart (`card-gap`), beside and below.
- A poster is 132 to 232 px wide, a landscape card 240 to 400 px. The count of the class
  holds while the cards stay within that. Where they would be wider, one more card stands in
  the row, and so on; where they would be narrower, one fewer.
- **A row** shows whole cards and 0.35 of the next one (`peek`), so its width is shared by the
  count and 0.35. The cut card says that there is more, without an arrow. A row that has no
  more cards than fit cuts none, and its cards keep the width they have in a full row. Its
  last page too begins with a whole card, so there may be room behind the last one.
- **A row of rank cards** has the count of landscape cards. The poster has 0.6 of the width of
  its card (`rank-poster`) and keeps the limits of a poster; the numeral has the rest.
- **A grid** shows whole cards only, from edge to edge. The cards of a last, shorter row stand
  below those above and are no wider.
- Controller mode keeps the counts: only the words below the cards grow.

### Parts of a page

- **Shell:** the bar at the top, and the content that scrolls under it. The content has the height
  of the bar and its banner as its top padding, with 24 px more, and as its `scroll-padding-top`,
  so that no focused control lies under them. While the mini player is there, the content keeps
  clear of it at the foot in the same way. The now-playing bar is 64 px tall, or more where its
  parts need a second row, and the hint bar 40 px. Both take their height from the content.
- **The bar** is 56 px tall (`bar-height`) and as wide as the window: the mark and the pages, then
  search, the bell and a menu with the accounts and Settings. The bell carries the number of unread
  notifications in a small box of `accent`.
  It is clear over a billboard or a show's header, and its words are then `on-video`. Behind them
  lies a `wash` that thins out to nothing at twice the height of the bar. It is solid `surface-1`
  with a `border` hairline below it everywhere else, and there too as soon as the page has
  scrolled. It is never blurred.
- **Artwork at the top of a screen** reaches the edges of the window and lies behind the
  bar. The text keeps to a column of 672 px on the wash, which thins out to the right of it;
  the lower edge fades into `canvas` in the 32 px before the next section.
- **Billboard.** 56 % of the height of the content, at least 280 px and at most 720 px
  (`billboard-height`), with a picture or without, so that the rows below it never move. In
  controller mode 44 %, so that a first row of wide cards is seen whole with it at 1280×800.
- **Rails:** a title, with an arrow behind it where it leads to the whole list, 12 px
  (`rail-title-gap`), then a single row of cards that scrolls sideways, with a 24 px fade at the
  cut edge. 32 px between rails (`rail-gap`).
- **Lists:** rows 44 px tall (56 px in controller mode), 12 px inner padding.
- **Settings:** the pages are listed at the left in groups, each under a `caption` in
  `text-muted`, from `md` on; below that a select above the page takes the place of the list; beside the list stands a column of setting groups, at most 768 px wide, 32 px
  apart, so that a heading stands clearly nearer to its own card than to the one above.
- **Dialogs:** 480 px wide (640 px for the two-column conflict dialog and the log viewer),
  centred, at most 80 % of the window height with an inner scroll, and never closer than 8 px to
  the sides of the window.
- **Drawers:** at the end edge, as tall as the window, 384 px wide and at most eleven twelfths
  of the window. The title and the actions stay; what is between them scrolls.

### Layers

| Token | Holds |
|---|---|
| `rail` | What lies on a row of cards: its arrows |
| `preview` | The preview of a card, over the row |
| `bar` | The bar at the top, over all content |
| `banner` | The banner below the bar |
| `video` | The frame of the mini player, around the hole the video is seen through; the hint bar, which is drawn after it |
| `toast` | Toasts, over dialogs too |

They are used as `z-(--z-bar)`. Menus, popovers, tooltips, dialogs and drawers have no token:
they are drawn after the app, in the order they were opened. A number on a dialog would put
the menus it opens behind it. `preview` and `toast` are used by nothing yet:
the preview and the toasts lie over the app as dialogs do.

## Elevation & Depth

Depth is shown by lighter surfaces, not by heavy shadows.

| Level | Surface | Shadow | Used for |
|---|---|---|---|
| 0 | `canvas` | none | Window |
| 1 | `surface-1`, `surface-2` | none | Chrome, cards |
| 2 | `surface-3` | none | Hover, secondary buttons |
| 3 | `surface-4` | `0 8px 24px rgba(0, 0, 0, 0.45)` | Menus, toasts, tooltips, preview cards, the mini player |
| 4 | `surface-4` over `scrim` | `0 16px 48px rgba(0, 0, 0, 0.55)` | Dialogs, drawers |

The bar at the top has no shadow: a hairline parts it from the content. The banner below it floats
on `surface-2` with the shadow of level 3.

In the light theme the shadows are `0 8px 24px rgba(21, 26, 36, 0.12)` and
`0 16px 48px rgba(21, 26, 36, 0.18)`, and raised layers and cards also get a `border` hairline. In the dark
theme a card has none: its surface is enough. Things inside a card are grouped by space; a line
is for a table, and for the edge of a part that scrolls.
The front matter holds both sets as `shadows`.

No blur effects (`backdrop-filter`) anywhere. They are expensive on a Steam Deck and
break the transparent player region
([docs/05-player.md](docs/05-player.md#player-ui)). A small picture scaled up under the
wash looks soft and is not blur.

## Shapes

Everything is a square or a rectangle with slightly rounded corners. Nothing is a pill.

- `rounded.md` (6 px) for every control: buttons, icon buttons, fields, select triggers, chips,
  navigation items, the track of a switch and of a segmented switch; also for avatars, cards,
  posters, banners, popovers and toasts.
- `rounded.lg` (8 px) for menus, whose items stand 4 px inside them, and for what lies over the page and is larger: dialogs, the search, the
  selection bar, the player's controls and the mini player, and for the two corners of a drawer
  that do not lie on the edge of the window.
- `rounded.sm` (4 px) for small things inside other things, whose corners then run alongside those
  around them: the items of a menu, the choices of a segmented switch, the thumb of a switch,
  checkboxes, badges, rows of a list, tooltips, thumbnails in lists.
- `rounded.xs` (2 px) for what is only a few pixels high or wide: progress and stat bars, the
  track and the thumb of a slider, page marks, the squares of the year.
- `rounded.full` for two things only: a radio button, which would look like a checkbox if it were
  square, and the dot that marks something new.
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
| `duration-slow` (260 ms) | Dialogs, drawers, the mini player shrinking, a new screen fading in |
| `delay-preview` (400 ms) | How long the pointer rests on a card before its preview opens. A key opens it at once |
| `duration-preview` (220 ms) | The preview growing out of its card |
| `scale-preview` (1.35) | How much wider the preview is than its card. It starts at the size of the card, and is at least 288 px wide (`preview-min`), or its buttons and facts would have no room |
| `scale-press` (0.97) | How far a button and a chip give way while they are pressed |
| `scale-pop` (0.96) | From what size a menu, a popover and a tooltip grow |
| `scale-beat` (1.2) | How large a count gets for a moment when it changes |
| `duration-shimmer` (1600 ms) | One pass of the loading shimmer |
| `easing-standard` | Things entering or moving |
| `easing-exit` | Things leaving |

- Motion explains where something came from. It never decorates.
- A field shakes once, 4 px to each side in `duration-slow`, when its value is refused. One that is
  checked while someone types does not: it would shake at every half-typed number.
- A count gives one beat when it changes, so that it is seen what an action did elsewhere. It
  gives none when it appears.
- What opens beside something grows out of the side that is nearest to it. The menus over a video
  open at once.
- The sign of the current choice, in tabs and in a segmented switch, glides to the next one.
- Animate `opacity` and `transform` only. There are three exceptions: the width and the height of
  that sign, which takes no part in the layout, the height of a row that was removed, and the
  circle (`clip-path`) of a change of the theme.
- A removed row fades and those below it close up, before it is taken away. If that is refused, it
  comes back. A tile of a grid only fades.
- Nothing loops except loading skeletons (a slow 1.6 s shimmer), the spinner of what is waited
  for, and the sign of a running scan.
- A new screen fades in over the page. The old one is gone at once, so nothing waits for it, and the
  first screen of all does not fade.
- The picture of a pressed card grows into the picture of the show page in `duration-slow`, while the
  rest fades. The page is waited for no longer than a moment (150 ms): without its picture it just
  fades in. Going back only fades, as the card may be out of sight.
- A theme that is picked spreads in a circle from the control that was used, in twice
  `duration-slow`. The look at the start and a change made by the system are there at once.
- Both are view transitions, which only `src/app/viewTransition.ts` starts. In a web view without
  them, with reduced motion and over a video, the change is made at once.
- Pictures never move by themselves, and nothing plays by itself. The billboard changes only
  when asked to, or to the card a controller rests on. A preview is movement the user starts, by resting on a card or by a key, and
  leaving the card ends it.
- With reduced motion: no slides, scales, shaking, beats, shimmer or bump, and the sign of a scan stands still; fades of at most 100 ms. A
  drawer and a preview then appear in their place and their full size.
- Player controls fade in and out in `duration-fast`: they lie over the picture.
- A blocked navigation move (no element in that direction) gives a 4 px "bump" in that
  direction and back.

## Voice & Content Strategy

- Plain words a non-technical person uses. "Player", "episode", "show", "folder".
  Never "backend", "resolve", "IPC", "manifest" in the UI.
- Say what happened and what to do next. "Could not reach AniList. Check your
  connection." with a Retry button.
- Sentence case. No exclamation marks. No jokes in errors.
- Buttons are verbs: "Play", "Add folder", "Keep mine". Never "OK" where a verb fits.
- Numbers are specific: "12 min left", "3 of 12 on disk".
- Facts about one thing stand apart by spacing. No dot, bar or other character between
  them.
- "Sub" and "Dub" are accepted terms and stay as they are.
- Never promise what Moonreel does not control: not "always available", not "free".
- Empty states say what goes there and offer one way to fill it.

## Components

Each primitive lives in `src/components/ui/`, each composed component (PosterCard,
EpisodeRow and the like) in `src/components/`. All of them support: both themes, pointer,
keyboard and controller, the states listed, and a controller size.

Focus is the ring of [Shapes](#shapes) everywhere. "Skeleton" stands for a shape of the same
size as what is loading. In a row marked *Planned.* the component does not exist, or no screen
has it in this form yet.

| Component | Variants | States | Notes |
|---|---|---|---|
| Button | primary, secondary, ghost, danger; md (36 px), large (48 px) | rest, hover, pressed, focus, disabled, loading | Loading keeps the width and swaps the label for a spinner. An icon may lead the label. |
| Icon button | ghost, on-video | as Button | On-video uses white at 90 % on a 40 % black disc |
| Input | one line, several lines, for a search | rest, hover, focus, invalid, disabled | `rounded.md`, on one line or several. 1 px `control-border`; focus adds the ring; invalid adds `danger` border, icon and message below, and one shake. A `text-muted` hint may stand below. One for a search has its icon at the start and a button that empties it |
| Select, menu | | open, item hover, item current, item disabled | Menus are `surface-4`, `rounded.lg`, 4 px padding, items with `rounded.sm`: 28 px tall in a menu, 36 px in the list of a select, 48 px in both in controller mode. An item may have a `text-secondary` line below that says why it is disabled; it stays readable and the item can still be reached by keyboard and controller |
| Switch, checkbox, radio | | off, on, focus, disabled | On = `accent` fill with `on-accent` mark |
| Slider | plain, range, seek bar | rest, hover, dragging, focus | 4 px track in `track`, so that its length is seen at any value. A range has two thumbs, which may meet and do not pass each other, with its name before and what is chosen after it on the line above; "Any" while both stand at the ends. Seek bar: the track grows to 6 px on hover; played `accent`, segments `info` and 2 px taller than the track above and below, so that more than their hue tells them from what was played |
| Tabs | underline (in-page), segmented (the views of one page, the status lists of My List, the days of the schedule) | rest, hover, current, focus | Current underline is `accent`, 2 px. Segmented tabs look like the segmented switch |
| Segmented switch | | rest, hover, current, focus | A few short choices side by side in one box, outlined in `control-border`, the current one on `accent-subtle` inside a 1 px `accent` ring, so that not only colour tells it. Radios, for a choice that sets something, such as Sub and Dub; where the choices change what is shown below, they are tabs |
| Chip | choice (one of a group, or several), removable | rest, hover, focus, selected, disabled | Choices that narrow what is shown, any of which can be off. As tall as any control, outlined in `control-border` on `surface-1`. A selected one is `accent` on `accent-subtle` with an `accent` outline and leads with a tick, for which every chip has the room, so that none moves. A group has a label and is one stop for the Tab key, with the arrow keys inside it. A removable chip stands for a filter that is set: `surface-3`, a cross behind the word, and a press anywhere on it takes it away |
| Badge | status, accent | | Icon plus word, in `caption`. It only tells; what can be pressed is a chip. It marks an exception: what is true of every row or card of a list, or is the normal case, has none |
| Avatar | 24, 36 (48 in controller mode) and 80 px | picture, first letter, figure | The picture of an account, square with `rounded.md`. Until there is one, or when it cannot be loaded, the first letter of the name on `surface-3`; without a name, a figure. It is never the only thing that names the account |
| Stat bar | plain, marked | | One amount among others of its kind. Label and value above a bar of 8 px, `text-secondary` on `surface-3`, as long as its part of the largest. The value is always written out. The marked one is `accent` and has a word beside its label that says why, such as "Your score". No animation |
| Poster card | with progress bar; with corner badge; with a list-status mark and a score; with buttons below | rest, hover, focus, loading, missing art | It is as wide as [its row](#cards-in-rows-and-grids) makes it. The status mark is an icon, with the word in its tooltip and in the card's description. The poster stands alone, without a box around it and its words. Its title has at most two lines, its facts one; a fact that does not fit beside the one before it takes a line of its own rather than be cut, as "New episode" does after a long count. Hover underlines the title. AniList's colour is behind the poster while it loads; missing art shows the title on `surface-3`. A progress bar lies on the poster, 8 px from its edges. Where a grid is there to get something done, as "Unmatched" and "Disk use" are, a secondary button and an icon button for the menu stand below the words, on one line across a row of cards |
| Landscape card | with progress bar | rest, hover, focus, loading (skeleton), missing frame | 16:9, for an episode on disk and nothing else, since only that has a real frame. The frame alone has `rounded.md`; below it the show, the episode and the time left, a line each, and more of a title in the tooltip. The progress bar lies on the frame as on a poster. A missing frame leaves `surface-3` with the number of the episode |
| Rank card | 1 to 10 | as Poster card | A poster with its place as a large numeral (`rank`) before it, whose foot stands on the lower edge of the poster and which the poster may cover by a part of its width, as it does with the 10. The place is a part of the card's name for a screen reader |
| Preview card | | opening, open, loading (the facts not known yet are skeletons) | What a poster card holds back: a picture with the buttons on its wash (Play or Resume, list status, the heart where there is an AniList account, More info; all `on-video`), then title, facts, the count on disk and two lines about the show, on `surface-4` with level 3 elevation. A poster stands whole beside the buttons where there is no wide picture. It grows out of its card and stays inside the window; the row under it does not move. One at a time. It opens on a rested pointer, which leaves the focus where it is, or on the key `I`, which takes the focus into it; it closes when the pointer leaves, on Escape, on the wheel and when the page scrolls. A press beside its buttons is one on the card. Not in controller mode and not at `xs`, where the quick view opens instead. Its buttons are in the card's menu too |
| Quick view | with a wide picture, with a poster | loading, open, error, offline | A dialog, 640 px wide: the picture on top with the title on its wash, facts, synopsis, the gold Play, the list button, the first episodes on disk and "Open page", which is the gold button where there is nothing to play. Without any picture it has the plain title of a dialog. While it is open it is the view, so its gold button is the only one |
| Billboard | with a wide picture, with a poster | loading (skeleton), one show, several shows, focus | Up to six shows, one at a time, and it changes only when asked: by the buttons for the previous and the next, or by a mark for each show, the current one longer and not only brighter. In controller mode it also shows the card that has had the focus for 300 ms. Title in `display-lg`, at most two lines, facts, two or three lines about the show, the one gold button of the screen in its large size, More info and the list button. All of it is `on-video` on the wash. It is as tall with a picture as without, and the words stand on its lower edge, so that the button keeps its place when another show comes. A poster stands after the words, and is left out where there is no room for it. A key has the two buttons, so the marks are for the pointer only and are left out in controller mode |
| Episode row | | rest, hover, focus, watched (number in `text-muted`, in `text-secondary` on a ticked row; tick icon), in progress (thin bar under the row, or on a large frame), selected (a tick box leads the row), loading, not on disk (`text-muted`, and it says so) | Whole row is the hit target; its menu button stands beside it. A frame of the episode leads the row where there is one, 16:9 with `rounded.sm`. On the show page the frame is large and there are two lines about the episode, its length and the tags of its file. At `xs` the lines about it are left out |
| List row | one line, two lines | rest, hover, focus, selected | |
| Choice menu | one of several, several | as Button, open | A secondary Button that names a filter and opens a menu. Once something is chosen it says what, or how many |
| Selection bar | | nothing selected, some, all | Stays at the bottom of the window while several rows are being chosen: `surface-4`, `rounded.lg`, `shadow-raised`. The count, what can be done with them, and "Done" in gold. The rows have a checkbox each and `selected` behind a chosen one |
| Person line | at the start, turned round | rest, hover, focus | A square portrait of 48 px, or the first letter of the name, then the name in `label` and what they are here in `caption`. All of it leads to their page where they have one. On `surface-2` with `rounded.md`, two in a row for a character and its voice |
| Setting group | with a title, with a sentence for all its rows | | Settings that belong together in one card (`surface-2`, `rounded.md`), the rows apart by their padding, without lines between them or boxes of their own. The title is in `heading` style above it. What holds for every row, such as from when a change counts, is said once under the title and is read with each control |
| Rail | poster, landscape and rank cards | loading (skeleton cards), scrolled, empty (left out, or one sentence) | No scrollbar; arrow buttons appear on pointer hover only, and the edge with more beyond it fades. It shows whole cards and [a part of the next](#cards-in-rows-and-grids). An arrow moves it by as many cards as are whole, and it comes to rest at the edge of a card. Small marks at the end of the title tell how many such pages there are, seen but not pressed, and left out above twelve. It is one stop for the Tab key: Left and Right move inside it, Home and End to its ends, and it remembers its card |
| Dialog | | open | Title, body, actions right-aligned with the primary last; Escape closes unless destructive work is in flight. A title that ends in the name of a show has at most two lines, so that a long name leaves the choices their room, and a tooltip holds the whole of it |
| Drawer | with actions, without | open, scrolled | Controls that belong to the page beside it and act at once, such as filters: there is nothing to confirm. It slides in from the end edge over the scrim. Title, close button, controls 24 px apart, and at the foot such actions as "Clear all". The focus starts on the first control; Escape, the button and a click outside close it and return the focus |
| Filter bar | | nothing set, some set, narrow | One line above a grid: the text field, the filters used most as menus, the sort, and "More filters", which opens a drawer. Below it stand the filters that are set, as removable chips with "Clear all" at the end. At `xs` and `sm` only the text field, the sort and "More filters" stay, and that button says how many are set |
| Search over the page | | before typing, results, waiting for some of them, nothing found | One field on `surface-4` near the top of the window, 640 px wide, with a scrim behind it, and what it finds below a hairline: groups with their name in `caption`, each result a link or a button of one or two lines with a picture or an icon before it. The arrows go through the results and the focus shows where they are. It is never taller than five sixths of the window, and scrolls inside |
| Calendar cell | rest, today | rest, hover, focus, past, loading | One day of the schedule: its name and date in `label`, then its episodes, each with time, title and number. `surface-2`, `rounded.md`; today is `accent-subtle` and says "Today", and nothing in it is `text-muted`. Past episodes are `text-secondary`. "In My List" and "On disk" are icons with words in a tooltip. Seven columns from `lg`, one day with tabs above it below that |
| Notification row | of a show, of something else | unread, read, hover, focus | A list row behind an icon for its kind: the show in `label`, what happened, and when in `caption`. The unread ones have an `accent` dot and "Unread" for a screen reader |
| List editor | with an account, without | open, saving, error, conflict | A dialog of the 640 px width: status, score, progress with "+1", dates, rewatches, notes, collections, in two columns from `sm` and in one below. What only an account has is left out without one, not disabled. Save is its gold button; Remove stands apart from it at the start of the row |
| Toast | info, success, warning, danger | one, stacked, spread | Icon, text, optional single action. The newest lies in front, and the edges of up to two older ones show behind it. The pointer or the focus on them spreads them, one above the other; in controller mode they always are |
| Banner | info, warning, blocking | | One line, one primary action, at most one secondary text link, optional dismiss. The action goes below the words where they do not fit beside each other. It floats below the top bar, with `rounded.md` and the shadow of level 3 |
| Tooltip | | | 500 ms delay for pointer; shown immediately on keyboard focus |
| Pagination | few pages, many | rest, hover, current, focus, at an end | Under a list that is read in pages: an arrow to each side of the page numbers, the current one on `accent-subtle` with a ring of `accent`. With more than seven pages it keeps seven places: the first, the last, those around the current one, and an ellipsis for the rest. Left out where there is one page |
| Popover | above, below | open | Controls or a list that do not fit beside their trigger. `surface-4`, level 3 elevation. One button can stay below what scrolls; Escape closes and returns focus |
| Year of days | | | 53 columns of seven cells, one for each day, at most 1024 px wide. Five shades: `surface-3` for nothing, then `accent` at 30, 50, 75 and 100 %. The months stand above in `caption`, and what the shades mean below. A sentence says the same for a screen reader |
| Progress bar, spinner, skeleton | | | On a picture the track of a progress bar is solid `surface-2`, so that the fill is seen whatever lies under it. Skeletons use `surface-3` on `surface-2` |
| Top bar item | page, menu | rest, hover, current, focus | Icon and label side by side in a box with `rounded.md`; the current page on `accent-subtle`. The [bar](#parts-of-a-page) goes by the layout class: at `xs` one "Menu" with all pages, at `sm` icons and the label of the current page, from `md` all labels. An item without its label has it as a tooltip. Where a language needs more room than there is, the button of the search narrows first, then labels are cut and have a tooltip. Over artwork an item is `on-video`, and the current one has an `on-video` line below it instead of the tint |
| Now-playing bar, mini player | | | Level 3 elevation |
| Player controls | | visible, hidden | White on a bottom `wash` that fades out above them; the only place text sits on video |
| Up next card | next of the show, from the queue | counting | On the video, above the controls: `surface-2`, level 3 elevation, a 16:9 frame, the seconds as text, the gold Play now, Cancel. A screen reader is told once, not every second |
| Hint bar | the watch screen, a layer, a card, anything else | | Button glyph plus verb, `caption` style, on `surface-1`. A glyph is what is printed on the controller in use, `label` style in a box of `surface-3` with a `control-border`, at least 24 px square; the signs of PlayStation, Menu and Plus are icons of 14 px. It wraps where the window is narrow |
| On-screen keyboard key | letter, wide, action | rest, focus, pressed | A secondary button at least 48 px tall, 13 in a row across at most 768 px. Shift is gold while it holds, and Done always. The keyboard lies over everything, dialogs too |
| Empty state | | | The mark, one sentence, one action |

## Do's and Don'ts

**Do**

- Keep gold for the primary action, the current place and focus.
- Let cover art provide the colour.
- Use lighter surfaces for depth.
- Show skeletons in the shape of what is loading.
- Test every screen at the least window, at 1280×800 and at 2560×1440, at 150 % text
  scale, in both themes and with a controller.
- Take every colour, size, radius, space and duration from the tokens.

**Don't**

- Don't use red as a brand or accent colour, or pure black as a surface.
- Don't put two gold buttons on one view. A dialog that is open is the view.
- Don't start anything by itself: no trailer, no billboard that turns, no row that scrolls.
- Don't crop a banner or a poster to 16:9.
- Don't draw glows or patterns on chrome. A slight gradient is allowed on a surface:
  two neighbouring surface tokens of the same hue, no accent colour, no more than one
  step apart, and never behind body text without the contrast pair still passing. Besides
  these there are five: artwork fading into `canvas`, the wash ending above the player
  controls, the cut edge of a row of cards, the cut edges of a list
  that scrolls in a box of its own, and the shimmer of a skeleton. Strong,
  multi-colour and other animated gradients stay out.
- Don't use blur.
- Don't put text on an image without the wash.
- Don't rely on hover: everything a hover reveals must also be reachable by focus and by
  a menu.
- Don't use colour alone to show a state.
- Don't write a raw hex value, pixel size or millisecond count in a component.
- Don't add a typeface, an icon set or a corner radius that is not listed here.
