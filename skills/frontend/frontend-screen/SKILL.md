---
name: frontend-screen
description: Wire a Moonreel screen to its data. Covers the route, TanStack Query over the typed src/api wrappers, host events, small Zustand stores, every state the documents list for the screen, error surfaces, keyboard and controller navigation, virtualised lists and screen tests. Use when adding or changing a screen in src/screens/, a route or provider in src/app/, a feature in src/features/, a query, a store, a host event subscription or a fixture in src/api/mocks/. Not for how the screen looks (moonreel-ui), its strings (i18n-strings) or a new command (tauri-ipc-feature).
license: GPL-3.0-or-later
---

# Wiring a Moonreel screen

Use these rules to wire a screen to the host: route, data, state, errors, input and tests.
Looks belong to `moonreel-ui`, strings to `i18n-strings`.

## Read first

| For | Read |
|---|---|
| What is on the screen, and each of its states | 02: [Conventions](../../../docs/02-screens-and-flows.md#conventions), [Routes](../../../docs/02-screens-and-flows.md#routes), the screen's own section, [Controller mode](../../../docs/02-screens-and-flows.md#controller-mode), [Shared states](../../../docs/02-screens-and-flows.md#shared-states) |
| Folders, commands, events, limits on the WebView | 03: [One picture](../../../docs/03-architecture.md#one-picture), [Repository layout](../../../docs/03-architecture.md#repository-layout), [Frontend](../../../docs/03-architecture.md#frontend), [IPC contract](../../../docs/03-architecture.md#ipc-contract), [Images](../../../docs/03-architecture.md#images), [Security model](../../../docs/03-architecture.md#security-model) |
| Packages, wrappers, the mock transport, checks | 19: [How to read the tables](../../../docs/19-stack.md#how-to-read-the-tables), [Frontend](../../../docs/19-stack.md#frontend), [Typed IPC](../../../docs/19-stack.md#typed-ipc), [Running the interface without the host](../../../docs/19-stack.md#running-the-interface-without-the-host), [Checks before a change is done](../../../docs/19-stack.md#checks-before-a-change-is-done) |
| Settings | 09: [Settings](../../../docs/09-settings.md). 07: [Settings storage](../../../docs/07-data-and-storage.md#settings-storage) |
| Errors | 10: [Principles](../../../docs/10-errors-and-recovery.md#principles), [Where errors appear](../../../docs/10-errors-and-recovery.md#where-errors-appear), [Automatic recovery](../../../docs/10-errors-and-recovery.md#automatic-recovery), [Catalogue](../../../docs/10-errors-and-recovery.md#catalogue) |
| Input and focus | 14: [Input modes](../../../docs/14-i18n-and-accessibility.md#input-modes), [Spatial navigation](../../../docs/14-i18n-and-accessibility.md#spatial-navigation), [Keyboard shortcuts](../../../docs/14-i18n-and-accessibility.md#keyboard-shortcuts) |
| Tests | 15: [Principles](../../../docs/15-testing.md#principles), [Frontend](../../../docs/15-testing.md#frontend), [End-to-end](../../../docs/15-testing.md#end-to-end) |
| Decisions, spikes, rules for every task | [17](../../../docs/17-decisions.md) (D16 to D18, G23, G41, G43, G44, G47, G49), appendix B ([S18](../../../docs/appendix-b-open-spikes.md#s18-steam-deck-input), [S23](../../../docs/appendix-b-open-spikes.md#s23-end-to-end-driver)), [AGENTS.md](../../../AGENTS.md) |

Each rule cites a decision number, or a document number and a section linked above.

## Files and route

- `src/screens/` has one folder per screen in 02. `src/app/` holds routing, providers and
  the shell layout. `src/features/` holds what more than one screen uses, such as the
  player, the show, the setup and the updates. `src/components/` holds composed components
  (03 Repository layout).
- Primitives live in `src/components/ui/`. Base UI is wrapped there once, so a screen
  never imports it (D16).
- One route per screen (03 Frontend). The paths are the table in 02 Routes. A new path
  goes into that table in the same change (AGENTS.md), and into `src/app/screens.ts` with the
  translation files it needs. Nothing else imports a screen: it is loaded when it is opened.
- Use React Router in data mode with `createHashRouter`. Create the router once, outside
  the React tree, and hand it to `<RouterProvider>` (G43, 19 Frontend).
- Use no route loader or action for data from the host, no framework mode and no server
  rendering (G43, 19 Frontend).
- Back follows the navigation history, and `/watch` is never left in it (02 Routes).
- On route change, focus goes to the screen's main heading target (14 Spatial navigation).

## Data and state

- Everything read from the host goes through TanStack Query, and query keys mirror
  command names (19 Frontend). Commands and events are the two tables in 03 IPC contract.
- Host events invalidate queries (19 Frontend). Subscribe through `src/api/`.
- Read settings with `settings_get_all()`. The host emits nothing when a setting changes:
  refetch through the query cache after `settings_set` (07 Settings storage).
- A setting applies at once. `settings_set` validates in Rust: never trust the page's own
  check alone. Show `app.setting_invalid` inline, next to the control (09, 10 Catalogue).
- Zustand holds small interface state only: input mode, toasts, the mirror of the
  playback session. One small store per feature, no global store. Server data never
  lives in a store (19 Frontend, 03 Frontend).

## Host access

- Reach the host only through the hand-written, typed wrappers in `src/api/` (D17,
  AGENTS.md). Never call the Tauri command or event API from anywhere else.
- Install no `@tauri-apps/plugin-*` package. Dialogs, updates, notifications and opening
  links are Rust commands (G44).
- Make no network call from the WebView and add no HTTP client (19 Frontend). Images
  load only through `moonreel-img://` (03 Images).
- Send IDs and typed options. Never send a file path or build a shell command. The user
  picks a path in an OS dialog that Rust opens (G41, 03 One picture).
- Titles and other outside text reach the DOM only as text (03 Security model).

When the screen needs a command or event that 03 IPC contract does not list:

1. Stop and follow `tauri-ipc-feature`. It covers a command, a host event or a persisted
   setting end to end (D18).
2. Make sure its wrapper is in `src/api/commands/<module>.ts`. The build fails when a
   command and its wrapper do not match (D17, 19 Typed IPC).
3. Make sure its fixture is in `src/api/mocks/`. The mock transport answers every command
   from fixture files (19 Running the interface without the host).

## States and errors

- Build every state the screen's section in 02 lists, and the rows of 02 Shared states
  that apply to it.
- Loading is a skeleton in the layout of the real content, never a full-screen spinner.
  Show it for anything over 400 ms. Over 8 s, add a line of text that says what is being
  waited for (02 Conventions).
- Offline means real requests failed, never an OS "online" flag (02 Shared states).
- Every state can be seen without the host: screens in `npm run dev:mock`, against
  `src/api/mocks/`; primitives and composed components in the `/dev/gallery` route (G47,
  15 Frontend).
- Rust returns a code and the page shows words: `errors.<code>.title`,
  `errors.<code>.body` and, if present, `errors.<code>.action`. An unknown code is not a
  crash: show `errors.<module>.generic` and the code in small print (10 Principles).
- Never show `detail` as the main message. It is English, for logs (03 IPC contract).
- One error, one surface. Take the surface from 10 Where errors appear and the action
  from the code's row in 10 Catalogue.
- Add no automatic retry in the page: the only ones are the rows of 10 Automatic recovery
  (10 Principles). Check in live documentation that the query cache adds none of its own.

## Input and lists

- A screen is not done until it works in all three input modes (02 Conventions).
- The page works the input mode out itself (`src/nav/inputMode.ts`). Gamepad input
  arrives as `moonreel://input/gamepad`: the host reads gamepads, not the WebView (G23).
- A controller's directions and the arrow keys move the focus by geometry
  (`src/nav/spatial.ts`). Nothing is registered: keep every control a real, focusable element,
  and mark what belongs together with `data-nav-group`, as `"row"` where Left and Right stay
  in it. A list with one tab stop also has `data-nav-roving` (14 Spatial navigation).
- A card or line of a show has `data-show`, and what has a menu has `data-nav-menu`: X, Start
  and the hint bar go by them (14 Controller mapping).
- Back closes the topmost layer; else leaves a text field; else goes back in history; on
  a page of the top bar it moves focus to its item there (14 Spatial navigation).
- Shortcuts are the tables in 14 Keyboard shortcuts. Single-letter ones are off while a
  text field has focus.
- In controller mode the hint bar names what the buttons do where the focus is (02 Controller
  mode).
- Virtualise long lists and poster grids with `@tanstack/react-virtual` (19 Frontend).
  Render at least one row beyond the viewport in every direction: a row that is not
  drawn cannot be reached by a direction (14 Spatial navigation). Restore scroll position on Back (02 Shared states).
- Steam Deck gamepad input is unproven until spike S18 has been run and written into
  appendix B. Do not build on it before that (AGENTS.md).

## Tests

- A key pressed right after a menu opens goes to what is behind it: wait until the menu has
  the focus.
- A test sits beside its source as `*.test.ts(x)` and never touches AniList, Kitsu, a
  tracker or AniSkip (AGENTS.md, 15 Principles).
- Render the screen against a mocked `src/api` in each state: loading, loaded, empty,
  error, offline, limited mode. Use the fixtures in `src/api/mocks/` that `dev:mock`
  uses, so a screen and its test cannot drift apart (15 Frontend).
- Render the screen with the pseudo-locale. The test fails on any visible string that is
  not bracketed (15 Frontend).
- Where a layout asks something new of the spatial navigation, add it with its places to
  `src/nav/spatial.test.ts` (15 Frontend).
- Player overlay: test that controls map to the right `player_command` calls and that
  capability flags hide what a back end cannot do (15 Frontend).
- Check accessibility through the project's small test helper, which calls `axe-core`
  directly. Add no wrapper package (15 Frontend, 19 Frontend).
- Seven end-to-end flows run the built app (15 The flows). When a screen changes what one of
  them presses or reads, change the flow with it.

## Pinned skills

| Skill | Use it for | Caveat |
|---|---|---|
| `react-router` | The router's own guidance | Its advice on route loaders and actions does not apply to data from the host (G43). Framework mode and server rendering are not used |
| `vercel-composition-patterns` | Compound components instead of boolean props | Some examples use React Native components. Only the patterns apply |
| `break-ui` | Feeding a finished screen worst-case data and reporting what breaks | A review step, for after the screen works. Its data switch lives in the gallery and the mock fixtures, never in a release build |

A project skill wins over a pinned one (G49, D18). Look every library API up in the live
documentation tool (Context7) with the version from the lock file, not from memory and
not from a skill's examples (19 How to read the tables).

## Checks

From 19 Checks before a change is done. Run each once, after the last edit.

- `src/` changed: `npm run lint`, `npm run typecheck`, `npm test`, `npm run format:check`
- IPC types or a command changed: `npm run gen:types`, `npm run gen:commands`
- `src/locales/` changed: `npm run i18n:check`
