---
name: moonreel-ui
description: How any Moonreel interface looks and behaves, following the Moonlit design system in DESIGN.md. Covers tokens, the primitives in src/components/ui/ (wrappers over Base UI), component states, motion, the three input modes, accessibility and the tone of UI text. Use when writing or changing a className or a style, a primitive in src/components/ui/, a composed component in src/components/, the look or the states of a screen in src/screens/, a transition or animation, the wording of UI text, or a token or component row in DESIGN.md.
license: GPL-3.0-or-later
---

# Moonreel UI

## Mission

Make every screen of Moonreel look and behave like one product: the Moonlit system in
[`DESIGN.md`](../../../DESIGN.md) (D13). Implement that file, do not reinterpret it; where
it lacks a case, extend it first (see "Changing the system"). Hand off by name (D18):
data wiring to `frontend-screen`, strings to `i18n-strings`.

## Read first

| For | Read |
|---|---|
| Tokens, components, do and don't | [`DESIGN.md`](../../../DESIGN.md), the whole file |
| What a screen contains and its states | [docs/02](../../../docs/02-screens-and-flows.md) |
| Strings, input modes, navigation, accessibility | [docs/14](../../../docs/14-i18n-and-accessibility.md) |
| Error wording and where an error shows | [docs/10](../../../docs/10-errors-and-recovery.md#where-errors-appear) |
| How tokens reach the code | [docs/18](../../../docs/18-design-workflow.md#from-designmd-to-code) |
| Packages, the mock mode, the checks | docs/19: [Frontend](../../../docs/19-stack.md#frontend), [mock mode](../../../docs/19-stack.md#running-the-interface-without-the-host), [checks](../../../docs/19-stack.md#checks-before-a-change-is-done) |
| Where files go | [docs/03](../../../docs/03-architecture.md#repository-layout) |
| Decisions cited here by number (D.., G..) | [docs/17](../../../docs/17-decisions.md) |

## Brand

Moonreel is a free desktop anime client used in the evening, often from a sofa with a
controller. The interface is a dim room: blue-black surfaces, one pale gold accent,
pill-shaped controls, soft corners, cover art as the only strong colour. It must never resemble a licensed
streaming service ([Overview](../../../DESIGN.md#overview)).

## Style foundations

| Topic | Rule | Source |
|---|---|---|
| Tokens only | Colours, type styles, radii, shadows, easings and durations come from the Tailwind theme generated from `DESIGN.md` (`src/styles/theme.generated.css`, never edited by hand). Spacing is Tailwind's default 4 px step, which equals the `spacing` tokens; no spacing variables are generated. Never write a raw hex value, pixel size or millisecond count in a component. | [18](../../../docs/18-design-workflow.md#the-generated-theme), [Do's and Don'ts](../../../DESIGN.md#dos-and-donts) |
| Primitives first | Primitives live in `src/components/ui/`. Use the components of the `DESIGN.md` table: Button; Icon button; Input, search field; Select, menu; Switch, checkbox, radio; Segmented switch; Slider; Tabs; Chip, badge; Poster card; Wide card; Featured show; Episode row; List row; Rail; Dialog; Toast; Banner; Tooltip; Progress bar, spinner, skeleton; Top bar item; Now-playing bar, mini player; Player controls; Hint bar; On-screen keyboard key; Empty state. Build a new one only when that table lists it or you have added it there | [Components](../../../DESIGN.md#components) |
| Composed | Composed components (PosterCard, EpisodeRow) live in `src/components/`, not in `ui/`. `DESIGN.md` lists those two in its table of primitives: the documents disagree, so take the path from docs/03 and the variants and states from the table | [03](../../../docs/03-architecture.md#repository-layout) |
| Base UI | Dialogs, menus, popovers, selects, comboboxes, tooltips and similar parts are built on Base UI (`@base-ui/react`). Wrap each part once in `src/components/ui/` and import Base UI nowhere else. Import per component (`@base-ui/react/dialog`) | D16, [19](../../../docs/19-stack.md#frontend) |
| Styling a part | Base UI ships no styles. Style every part with tokens through `className` and its `data-*` state attributes (`data-highlighted`, `data-starting-style`, `data-ending-style`), so enter and exit motion stays plain CSS transitions | [19](../../../docs/19-stack.md#frontend) |
| Library APIs | Base UI parts and props, Tailwind syntax, any other package: look it up in the live documentation tool (Context7) with the version from the lock file. Not from memory, not from a skill's examples | [19](../../../docs/19-stack.md#how-to-read-the-tables) |
| Variants | Declare variants with `class-variance-authority`. Join classes with the `cn()` helper built from `clsx` and `tailwind-merge` | [19](../../../docs/19-stack.md#frontend) |
| Icons and font | Icons come from `lucide-react`, one icon per import, sized as [Shapes](../../../DESIGN.md#shapes) says. Manrope is bundled (`@fontsource-variable/manrope`); no font is ever fetched from the network | [19](../../../docs/19-stack.md#frontend) |
| Left out on purpose | No animation library, no form library, no date library (`Intl` is enough). Do not add one | [19](../../../docs/19-stack.md#frontend) |
| Motion | Use the duration and easing tokens (`duration-(--duration-base)`). Animate `opacity` and `transform` only | [Motion](../../../DESIGN.md#motion--micro-interaction), [18](../../../docs/18-design-workflow.md#the-generated-theme) |
| Both themes | Use semantic tokens (`bg-surface-2`, `text-text-muted`), which switch with the theme. Never read the theme in JavaScript | [18](../../../docs/18-design-workflow.md#the-generated-theme) |
| Three inputs | Every interactive element works with a pointer, a keyboard and a controller: it is registered with the navigation manager in `src/nav/`, has a visible focus ring, and has the controller size. Until `src/nav/` and controller mode exist, check pointer, keyboard and focus ring, and still build the controller size | [Components](../../../DESIGN.md#components), [14](../../../docs/14-i18n-and-accessibility.md#spatial-navigation) |
| Colour | One primary action (gold) per view. No blur, no pure black surfaces, no red accent. Only slight gradients between neighbouring surface tokens, artwork fading into `canvas`, the wash ending above the player controls, the cut edge of a row of cards and the skeleton shimmer. Text over artwork stands on the `wash` | [Do's and Don'ts](../../../DESIGN.md#dos-and-donts) |
| Class order | The formatter fixes it (Prettier with the Tailwind class-order plugin). Never sort classes by hand | G45 |

## Accessibility

| Rule (target: WCAG 2.2 AA) | Source |
|---|---|
| Text uses only the colour pairs in the contrast table of `DESIGN.md` | [Measured contrast](../../../DESIGN.md#measured-contrast) |
| Every icon-only control has a translated accessible name and a tooltip | [Shapes](../../../DESIGN.md#shapes), [14](../../../docs/14-i18n-and-accessibility.md#accessibility) |
| Use native elements (`button`, `a`, `input`) before ARIA | [14](../../../docs/14-i18n-and-accessibility.md#accessibility) |
| State is never shown by colour alone | [14](../../../docs/14-i18n-and-accessibility.md#accessibility) |
| Dialogs and menus trap focus and return it to the opener | [14](../../../docs/14-i18n-and-accessibility.md#spatial-navigation) |
| Respect reduced motion through the root switch (`data-motion`); do not check the media query per component | [18](../../../docs/18-design-workflow.md#the-generated-theme) |
| Layouts survive 150 % text scale and 40 % longer strings at 1280×800 | [14](../../../docs/14-i18n-and-accessibility.md#accessibility), [14, layout](../../../docs/14-i18n-and-accessibility.md#layout-for-other-languages) |

## Writing tone

Plain, specific, calm. Sentence case, no exclamation marks, verbs on buttons, no
internal terms ("backend", "resolve", "manifest"). Say what happened and what to do
([Voice](../../../DESIGN.md#voice--content-strategy)). Every string goes in
`src/locales/en/<namespace>.json` and is read through i18next; no literal text in JSX.
Keys, plurals and files belong to `i18n-strings`.

## Rules

| | Rule | Source |
|---|---|---|
| Do | Start from the screen's entry in docs/02 and build every state it lists: loading (a skeleton in the shape of the content), loaded, empty, error, offline, limited mode | [02](../../../docs/02-screens-and-flows.md#conventions), [15](../../../docs/15-testing.md#frontend) |
| Do | Take data only through `src/api/`, never from `invoke()` directly; that wiring belongs to `frontend-screen` | [03](../../../docs/03-architecture.md#frontend) |
| Do | Virtualise poster grids and long lists; the rules for it are in `frontend-screen` | [03](../../../docs/03-architecture.md#frontend) |
| Do | Add every primitive and composed component to the development gallery (`/dev/gallery`), in both themes and in controller size | [15](../../../docs/15-testing.md#frontend) |
| Do | Write a test beside each primitive (`*.test.tsx`): every state `DESIGN.md` lists for it, with axe checks through the project's test helper | [15](../../../docs/15-testing.md#frontend), [`AGENTS.md`](../../../AGENTS.md) |
| Don't | Invent a colour, radius, shadow, font size or animation | [Do's and Don'ts](../../../DESIGN.md#dos-and-donts) |
| Don't | Hide a feature behind hover only | [Do's and Don'ts](../../../DESIGN.md#dos-and-donts) |
| Don't | Size anything to the length of the English text | [14](../../../docs/14-i18n-and-accessibility.md#layout-for-other-languages) |
| Don't | Paint an opaque background or use `backdrop-filter` on the player route | [05](../../../docs/05-player.md#player-ui) |
| Don't | Name the source site or promise availability in any string | [Voice](../../../DESIGN.md#voice--content-strategy), [`AGENTS.md`](../../../AGENTS.md) |

## Expected behaviour

1. Read the screen's section in docs/02 and the relevant component rows in `DESIGN.md`.
2. List the states and inputs the piece must support.
3. Reuse or extend primitives; add strings to the locale files (`i18n-strings`).
4. Build, then look at it: `npm run dev:mock` serves the whole interface in a browser
   from the fixtures in `src/api/mocks/` (G47). Check the `/dev/gallery` route
   (development builds only) in dark, light and controller size.
5. Use the pinned third-party skills below at their moments (D18). Where one disagrees
   with `DESIGN.md` or with this skill, it loses (G49).
6. Run the quality gates and the checks below and report which you ran.

| When | Pinned skill | What it does, and its caveat |
|---|---|---|
| Building or cleaning up a screen | `deslop-ui` | Keeps text and decoration down. It bans every gradient, but `DESIGN.md` allows artwork to fade into the page and slight surface gradients. It prefers logos to brand names; the documents win on both |
| A component or screen works | `break-ui` | Hunts for what breaks: long text, empty and very large data, narrow windows, keyboard-only use. Its data switch lives in the gallery and the mock fixtures, never in a release build |
| Motion was added or changed | `review-animations` | Ask for it by name; it does not load by itself. It suggests blur to hide a crossfade; `DESIGN.md` forbids blur and wins |
| A component grows variants or slots | `vercel-composition-patterns` | Compound components instead of boolean props. Some of its examples use React Native components; only the patterns apply |

## Changing the system

1. When `DESIGN.md` lacks a token or component, propose it there first: the token in the
   front matter, its role in the text, a row in the component table, and, for a text
   colour, its measured contrast.
2. Regenerate the theme (`npm run design:export`), run the linter
   (`npm run design:lint`) and, after a colour change, `npm run design:contrast`. The
   linter is `@google/design.md`; the export is the project's own script
   ([S17](../../../docs/appendix-b-open-spikes.md#s17-designmd-tooling)).
3. Then change the code. A review's or a skill's output never overrides `DESIGN.md`
   ([18](../../../docs/18-design-workflow.md#using-skills-while-building)).

## Required output structure

- New component: a file in `src/components/ui/` (primitive) or `src/components/`
  (composed), its test beside it as `*.test.tsx`, a gallery entry, locale keys if it has
  text, and a row in `DESIGN.md` if it is a new primitive.
- New screen: `src/screens/<name>/` with the screen component, its states, its
  navigation sections, its locale namespace file, and tests against a mocked `src/api`.

## Quality gates

- [ ] Seen in the gallery: dark, light, controller size, 150 % text scale, pseudo-locale
- [ ] Operated with keyboard only, and with a controller once controller mode exists
- [ ] No literal strings; no raw hex, px or ms (search changed styles for `#`, `px`, `ms`)

## Checks

From [docs/19](../../../docs/19-stack.md#checks-before-a-change-is-done). Run each once,
after the last edit, for the areas the change touched.

| Changed | Run |
|---|---|
| `src/`, scripts, frontend configuration | `npm run lint`, `npm run typecheck`, `npm test`, `npm run format:check` |
| `src/locales/` | `npm run i18n:check` |
| `DESIGN.md` | `npm run design:check` |
