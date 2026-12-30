# 18. Design foundation and workflow

The brief asked for a solid design base "like the design.md or awesome-design-skills".
This document records what was looked at, what was chosen, and how the design files turn
into code and stay honest.

## What exists

| File | What it is |
|---|---|
| [`DESIGN.md`](../DESIGN.md) | The design system "Moonlit": tokens in machine-readable front matter, usage rules in prose. The single source of truth for how Moonreel looks and speaks. |
| [`skills/design/moonreel-ui/SKILL.md`](../skills/design/moonreel-ui/SKILL.md) | A project skill that tells a coding agent how to build UI against `DESIGN.md`: what to read, the rules, the checks. |
| [02-screens-and-flows.md](02-screens-and-flows.md) | What each screen contains and every state it can be in. |
| [14-i18n-and-accessibility.md](14-i18n-and-accessibility.md) | Strings, input, navigation and accessibility requirements. |

## What was explored

| Source | What it offers | Verdict |
|---|---|---|
| **The DESIGN.md format** (an open specification with a command-line tool; alpha; Apache-2.0) | One Markdown file: YAML front matter with `colors`, `typography`, `rounded`, `spacing`, `components` tokens that can reference each other (`{colors.accent}`), followed by fixed prose sections (Overview, Colors, Typography, Layout, Elevation & Depth, Shapes, Components, Do's and Don'ts). The tool can lint a file, diff two versions and export tokens to Tailwind, JSON and DTCG formats. | **Adopted as the file format.** It is plain text, readable by people and agents, and independent of any design tool. |
| **awesome-design-skills** (a public collection of 67 design "skills", MIT) | Each skill is a pair: a `SKILL.md` that instructs an agent (mission, brand, style foundations, accessibility, writing tone, do and don't, expected behaviour, quality gates) and a `DESIGN.md` with a look. | Five were read in full (the ones closest to a media app and a ten-foot UI). They are thin: generic palettes and rules, none designed for a poster-heavy desktop app that also works with a controller. **The pairing was adopted; none of the looks was.** |
| **A catalogue of DESIGN.md files modelled on well-known brands** | Ready-made looks in the same format | **Not used.** Looking like someone else's product is the opposite of the goal ([01](01-product-scope.md#anti-goals)), and most entries are paid. Nothing was opened. |
| **Design skills already installed in an agent setup** | Process skills for critique, accessibility audits, UX writing, design-system work | **Used as review steps** (table below), not as the source of the look. |

Why Moonreel has its own system and not an adopted one: the app has unusual needs that
generic systems do not address together: a transparent video region that forbids blur and
opaque layers, three input modes with a controller size for every component, cover art as
the dominant colour, and a legal reason to look like nothing else.

## How the direction was chosen

Three directions were compared side by side:

| Direction | Character | Outcome |
|---|---|---|
| **Moonlit** | Blue-black night surfaces, pale moon-gold accent, square shapes with slightly rounded corners, Manrope | Chosen ([D13](17-decisions.md)) |
| Ink | Near-black with vermilion, sharp corners, condensed headings | Rejected: closest to existing streaming services |
| Projector | Warm charcoal and amber, serif headings | Rejected |

## From DESIGN.md to code

```
DESIGN.md ──lint──► ok?
    │
    └──export──► src/styles/theme.generated.css ──► Tailwind v4 utilities ──► components/ui ──► screens
                 (never edited by hand)
```

| Script | Does |
|---|---|
| `npm run design:lint` | Runs the DESIGN.md linter on the file: broken token references, missing sections, contrast warnings |
| `npm run design:export` | Runs `scripts/design-export.mjs`, which writes `src/styles/theme.generated.css` from the front matter |
| `npm run design:check` | Runs the export in memory and fails if the committed file differs. Runs in CI, so the theme cannot drift from `DESIGN.md` |
| `npm run design:contrast` | Recomputes every pair in the contrast tables of `DESIGN.md`, see-through backgrounds blended, and fails if a stated ratio is wrong or below its level. A row it cannot read fails too |

**The tool lints; the project exports.** Spike S17
([appendix B](appendix-b-open-spikes.md#s17-designmd-tooling)) ran `@google/design.md`
0.5.0: its linter accepts the file, and its Tailwind export cannot produce the theme
below. `design:export` is therefore `scripts/design-export.mjs` (read the YAML front
matter, write this CSS). Everything it writes is in the front matter, including
`shadows`, `breakpoints`, `layout`, `z`, `fluid`, `controller.typography`, `motion.reduced`
and the font stack `fonts.sans`. The linter warns that it does not know some of these groups; that is expected.

### The generated theme

Tailwind CSS v4 reads design tokens from CSS variables declared in `@theme`; each
namespace creates utilities (`--color-*` → `bg-*`, `text-*`, `border-*`; `--radius-*` →
`rounded-*`; `--text-*` → font sizes with paired line height and weight; `--font-*`;
`--ease-*`; `--shadow-*`; `--container-*` → container queries such as `@md:`). Verified against Tailwind's documentation on 2026-12-25.

```css
/* src/styles/theme.generated.css — generated from DESIGN.md, do not edit */
@theme {
  /* Tailwind's own palette, sizes and curves are dropped. */
  --color-*: initial; /* and radius, text, shadow, ease, container */

  --color-canvas: #0C1018;
  --color-surface-1: #121722;
  /* … every colors.* token … */
  --color-text-muted: #8B98AE;
  --color-accent: #E9D8A6;

  --font-sans: "Manrope Variable", "Manrope", "Noto Sans", /* … */ sans-serif;

  --text-body: 0.875rem;
  --text-body--line-height: 1.25rem;
  --text-body--font-weight: 500;
  /* … every typography.* style … */
  --text-display-lg: clamp(1.75rem, 1.0321rem + 1.7949cqw, 3.5rem); /* a fluid one */

  --radius-sm: 4px;
  --radius-md: 6px;
  --radius-lg: 8px;
  /* … every rounded.* token … */

  --ease-standard: cubic-bezier(0.2, 0, 0, 1);
  --ease-exit: cubic-bezier(0.4, 0, 1, 1);

  --shadow-raised: 0 8px 24px rgb(0 0 0 / 0.45);
  --shadow-dialog: 0 16px 48px rgb(0 0 0 / 0.55);

  --container-xs: 40rem;
  /* … every breakpoints.* width … */
}

:root {
  color-scheme: dark;
  --duration-fast: 120ms;
  --duration-base: 180ms;
  --duration-slow: 260ms;
  /* … every motion.duration-*, delay-* and scale-* token … */

  --bar-height: 3.5rem;
  --billboard-height: clamp(17.5rem, 56cqh, 45rem);
  /* … every layout.* token but the classes … */

  --z-bar: 30;
  /* … every z.* token … */
}

[data-theme="light"] {
  color-scheme: light;
  --color-canvas: #F5F6F9;
  /* … every colors.light.* token, same names, and the light shadows … */
}

[data-input="controller"] {
  --text-body: 1rem;
  --text-body--line-height: 1.5rem;
  /* … the one-step-up sizes from DESIGN.md … */
}

[data-motion="reduced"] {
  --duration-fast: 0ms;
  --duration-base: 0ms;
  --duration-slow: 100ms;
}

/* layout.classes: what each class sets on an element inside the content. */
@utility layout-classes {
  --page-padding: 1rem;
  --cards: 3;
  --cards-wide: 2;
  @container (width >= 56rem) {
    --page-padding: 1.5rem;
    /* … */
  }
  /* … */
}

/* A style with tabular figures: merged with the size of the same name. */
@utility text-numeric {
  font-feature-settings: 'tnum';
}
```

Notes for the builder:

- Sizes are exported in rem (16 px = 1 rem). `ui.text_scale` sets the root font size.
- Spacing uses Tailwind's default 4 px step (`p-4` = 16 px), which equals the `spacing`
  tokens, so no spacing variables are generated.
- Durations and layers have no theme namespace in Tailwind v4, and neither have the `layout`
  tokens. They are plain variables, used as `duration-(--duration-base)`, `z-(--z-bar)` and
  `h-(--bar-height)`.
- The `breakpoints` are container queries (`@md:`), because a rem in a container query is the
  root's font size, which the text-scale setting changes, and a rem in a viewport query is
  the browser's own. They replace Tailwind's container sizes, whose names they share: so
  `max-w-md` and the like are not for use, and widths are steps of the spacing
  (`max-w-112`). `scripts/theme-names.test.mjs` refuses a transition without a duration of the theme, a width by name and a container
  query the theme does not have. Tailwind's viewport variants (`md:`) are still there for the
  screens that have not moved to the classes.
- A style under `fluid` grows in a straight line from the size given there, at the first
  breakpoint, to its `fontSize`, at the last.
- `cqh` in `billboard-height` is the height of the nearest container that has one: with
  `@container`, which measures the width alone, it is the window's.
- Colour tokens named `text*` produce utilities such as `text-text-muted`. That is
  intended: the first `text-` is the utility, the rest is the token.
- The root element carries `data-theme`, `data-input` and `data-motion`. Components never
  read the theme in JavaScript.
- The first paint already has the stored look. Before it creates the window, the host sets
  its background to the canvas of the theme and adds an initialisation script that puts
  theme, motion and text size on the root element. The page holds no inline script, which
  its content security policy would refuse; the host's script is run by the web view and was
  seen to run before the page's own in a built app on Linux. The script's values are those
  of the app's start, so the page keeps the look it applied last in the session storage, which
  the script prefers after a reload. Under `system` the script and the page follow the system.
  The window behind them is created with the dark canvas and gets the light one as soon as it
  exists, if the system is light; a later change of the system reaches it at the next start.
- Tailwind scans `src/` alone for class names, so that the documents add none to the build.
- Component tokens (`components.*` in the front matter) are not exported as utilities.
  They are the specification that `src/components/ui/` is checked against in review.

## Using skills while building

`moonreel-ui` is always used. The skills marked "pinned" come with the repository
([D18](17-decisions.md) says where each of them does not apply). The rest are names
from one agent setup on 2026-12-25, and equivalents will do.

| Moment | Skill | What it gives |
|---|---|---|
| Writing or changing any UI | `moonreel-ui` (this repository) | The rules and checks for this project |
| Wiring a screen to its data | `frontend-screen` (this repository) | Routes, queries, the typed `src/api` wrappers, states, tests |
| Writing Tailwind classes or theme code | `moonreel-ui`, with the live Tailwind documentation for syntax | The project's tokens, and current v4 syntax instead of a skill's copy of it |
| A component that grows variants or slots | `vercel-composition-patterns` (pinned) | Compound components instead of boolean props |
| A new screen or a hard layout problem | `frontend-design`, `design-skills:interaction-design` | Options before code; state and motion thinking |
| Adding a token or component | `design-skills:design-systems` or `design:design-system` | Naming, variants, consistency audit |
| Writing UI text | `i18n-strings` (this repository), then `design-skills:ux-writing` or `design:ux-copy` | Keys and plurals; wording checked against the voice rules |
| While building a screen, and when cleaning one up | `deslop-ui` (pinned) | Less text and less decoration |
| After a component or screen works | `break-ui` (pinned) | Realistic worst-case data through the mock fixtures, and a list of what broke |
| After adding or changing motion | `review-animations` (pinned; ask for it by name) | A strict review of every transition |
| After a screen is built | `design-skills:design-critique` or `design:design-critique` | Heuristic review, with screenshots from the gallery |
| Before each milestone | `design-skills:accessibility-audit` or `design:accessibility-review` | WCAG pass |

A skill's output never overrides `DESIGN.md`. If a review finds the system lacking,
change `DESIGN.md` first ("Changing the system" in the project skill), then the code.

## Review gates

What has to hold before a stage of the [roadmap](16-roadmap.md) counts as done, beside
its own "done when".

| Stage | Gate |
|---|---|
| B. Foundations | `DESIGN.md` lints; the theme is generated and `design:check` passes; the contrast script passes; every primitive and composed component of the [component table](../DESIGN.md#components) is in the gallery in both themes and in controller size, but for [the parts that are looked at on their screen](15-testing.md#frontend) |
| C. Cinema interface | Every screen shown in all the states [02](02-screens-and-flows.md) lists for it; one design critique per screen; light theme checked; all error texts from [10](10-errors-and-recovery.md) read aloud once for tone; the player's controls reviewed on real video: legibility over bright and dark scenes, hide and show timing, no opaque layers |
| D. Accounts | The same for every screen an account adds, with and without an account |
| E. Finish | Every screen walked with a controller at 1280×800; full accessibility audit; pseudo-locale and 150 % text scale pass on every screen |

## Assets still to be made

Not designed in these documents:

| Asset | Notes |
|---|---|
| App icon | A cat sitting on a crescent moon, drawn larger at 32 px and below. Must not resemble any streaming service's mark. The drawings are in `src-tauri/icons/source/`, and `node scripts/icons.mjs` makes the icons from them (it needs `rsvg-convert`). |
| Controller button glyphs | Four sets (`ui.gamepad_glyphs`). Use an openly licensed set and record its licence in the third-party list ([13](13-legal-and-distribution.md#third-party-components)) |
| README screenshots | Taken with placeholder posters ([13](13-legal-and-distribution.md#the-projects-public-face)) |
