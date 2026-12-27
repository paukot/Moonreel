---
name: i18n-strings
description: Add or change any text a Moonreel user reads or a screen reader speaks. Covers the locale files in src/locales/, key names, plurals, variables, dates and numbers, the text for error and toast codes that come from Rust, host-side strings (tray, OS notifications, mpv hints), accessible names, wording and tone, and adding a language. Use when a change touches src/locales/, adds or rewords a label, message, tooltip, placeholder, alt text or aria-label in src/, adds an error code that needs an entry in errors.json, adds a host.* string to common.json, or adds a language to languages.json.
license: GPL-3.0-or-later
---

# Strings and translations

Every string a user reads or a screen reader speaks is translatable from the first
commit, and English ships first (D14). Use this checklist to add, change or translate
one. The set-up is `src/app/i18n.ts`, the words for an error code come from
`src/app/errorText.ts`, and a new namespace is added to the type declaration in the first.

## Read first

| For | Read |
|---|---|
| Files, keys, tooling, adding a language | [14, Translations](../../../docs/14-i18n-and-accessibility.md#translations) |
| Accessible names, live regions, `lang` | [14, Accessibility](../../../docs/14-i18n-and-accessibility.md#accessibility) |
| Wording and tone | [`DESIGN.md`, Voice & Content Strategy](../../../DESIGN.md#voice--content-strategy) |
| Error wording and its English source | [10, Principles](../../../docs/10-errors-and-recovery.md#principles) and [Catalogue](../../../docs/10-errors-and-recovery.md#catalogue) |
| How codes and params reach the page | [03, IPC contract](../../../docs/03-architecture.md#ipc-contract) |
| English source text of a screen | The sketches in [02](../../../docs/02-screens-and-flows.md) |
| Fixed notice wording | [13, In-app notices](../../../docs/13-legal-and-distribution.md#in-app-notices) |
| The i18next row; looking an API up | [19, Frontend](../../../docs/19-stack.md#frontend), [How to read the tables](../../../docs/19-stack.md#how-to-read-the-tables) |
| The decision; rules for every task | [D14](../../../docs/17-decisions.md#d14-translations-translatable-from-day-one-settled), [`AGENTS.md`](../../../AGENTS.md) |

## Where strings live

| Path | Holds |
|---|---|
| `src/locales/languages.json` | The registry: tag, own name, English name, completeness |
| `src/locales/en/<namespace>.json` | The source, one namespace per file: `common` (buttons, units, generic words), `nav`, `home`, `search`, `show`, `player`, `library`, `downloads`, `history`, `settings`, `setup`, `engine`, `trackers`, `notices`, `a11y`, `errors`. Loaded on demand per screen; `common` and `errors` are always loaded |
| `src/locales/<tag>/` | The same files with the same keys. Tags are BCP 47 (`pl`, `pt-BR`, `zh-CN`). A missing key falls back to `en`, key by key |

Source: [14](../../../docs/14-i18n-and-accessibility.md#where-strings-live). Its key
examples begin with the file's name (`show.header.continue_episode`), but `host.*` keys
are in `common.json`. How a lookup names its namespace is i18next API: look it up.

## Keys and messages

| Rule ([14](../../../docs/14-i18n-and-accessibility.md#key-and-message-rules)) | Example |
|---|---|
| Name a key for its place and purpose, not its English words | `show.header.continue_episode`, not `continue_ep_n` |
| Variables use i18next interpolation | `"Continue Ep {{episode}}"` |
| Plurals use i18next plural suffixes, never string building | `downloads.count_one`, `downloads.count_other`, and the forms each language needs |
| Never assemble a sentence from fragments | One key for "{{count}} episodes need about {{size}}", not three |
| Format units, dates, times and numbers with `Intl` in the active locale. No date library is installed ([19](../../../docs/19-stack.md#frontend)) | `Intl.RelativeTimeFormat` for "in 2 days" |
| Show titles, episode numbers and anything from AniList or the source are data: never translate them. Which title is shown follows `ui.title_language`, not the UI language | |
| No text in images or icons | |
| Give each key that is not obvious a translator note in `en/_notes.json` | `"player.skip.intro": "Button over the video, max ~14 characters"` |
| Take the English text from the screen's sketch in [02](../../../docs/02-screens-and-flows.md), whose wording is the English source text, or, for an error, from the catalogue in 10. If you reword it, correct that document in the same change ([`AGENTS.md`](../../../AGENTS.md#when-documents-and-reality-disagree)) | |

## In components

| Rule | Source |
|---|---|
| No literal user-visible string in a component: everything goes through `src/locales/` | [`AGENTS.md`](../../../AGENTS.md#conventions) |
| The lint rule makes literal text in JSX and in `aria-label`, `title` and `placeholder` props an error outside tests | [14](../../../docs/14-i18n-and-accessibility.md#tooling) |
| Keys are typed through the resource type declaration. Look up the i18next and react-i18next API with the live documentation tool (Context7) and the version from the lock file, not from memory or a skill's examples | [19](../../../docs/19-stack.md#frontend), [rule 1](../../../docs/19-stack.md#how-to-read-the-tables) |
| A language switch applies at once, without a restart | [14](../../../docs/14-i18n-and-accessibility.md#choosing-the-language) |
| The page's `lang` follows the UI language; a show title in another script is wrapped with its own `lang` | [14](../../../docs/14-i18n-and-accessibility.md#accessibility) |

## Text that starts in Rust

Rust never produces user text. It sends codes and params; the page supplies the words.

| Text | Rule | Source |
|---|---|---|
| Errors | A failure crosses IPC as `CommandError { code, params, retryable, detail }`. The page looks up `errors.<code>.title`, `errors.<code>.body` and, if present, `errors.<code>.action` | [10](../../../docs/10-errors-and-recovery.md#principles), [03](../../../docs/03-architecture.md#ipc-contract) |
| `detail` | English, for logs and the diagnostics view. Never shown as the main message. It and log lines are the only English text Rust produces | [03](../../../docs/03-architecture.md#ipc-contract), [14](../../../docs/14-i18n-and-accessibility.md#rust-never-produces-user-text) |
| A new code | `errors.json` has one entry per code in the catalogue. Add the catalogue row and the `en/errors.json` entry in the same change. Codes are stable: never rename one, add a new one. `body` is the catalogue's message, `title` a short heading; `action` arrives with the button that shows it | [10](../../../docs/10-errors-and-recovery.md#catalogue), [14](../../../docs/14-i18n-and-accessibility.md#where-strings-live) |
| Params | The catalogue's Params column names the variables. It writes them as `{tool}`; the locale file uses `{{tool}}`. Params are `string \| number` values for the translated message; numbers and units are formatted with `Intl` in the active locale | [10](../../../docs/10-errors-and-recovery.md#catalogue), [03](../../../docs/03-architecture.md#ipc-contract), [14](../../../docs/14-i18n-and-accessibility.md#key-and-message-rules) |
| Unknown code | The page shows `errors.<module>.generic` and the code in small print, so `errors.json` needs a `generic` entry for every module in the catalogue | [10](../../../docs/10-errors-and-recovery.md#principles) |
| Host toasts | Arrive as `moonreel://notify/toast` with `{ code, params, level }`: a code, never text. An error code's text is in `errors`, any other code's in `notices.json` as `toast.<code>` | [03](../../../docs/03-architecture.md#events), [14](../../../docs/14-i18n-and-accessibility.md#rust-never-produces-user-text) |
| Tray menu, OS notifications, native dialog titles, mpv `show-text` hints | `host.*` keys in `common.json`. The page sends them with `app_set_host_strings(map)` on start and on every language change; the host keeps them in memory and in the setting `ui.host_strings`. Never an English literal in Rust | [14](../../../docs/14-i18n-and-accessibility.md#strings-used-outside-the-page) |
| The mpv `show-text` hint | Accepted by mpv on Linux (spike S4). Windows and macOS are unproven | [S4](../../../docs/appendix-b-open-spikes.md#s4-mpv-control-socket) |

Hand off: a changed command, event or setting goes to `tauri-ipc-feature`; the Rust side
of a code to `rust-host-work`; how upstream messages map to codes to `engine-pack-change`.

## Accessible names

Source: [14](../../../docs/14-i18n-and-accessibility.md#accessibility). How a control
looks and which primitive it uses belongs to `moonreel-ui`.

- Every icon-only control has a translated accessible name from `a11y.json`, and a
  tooltip ([`DESIGN.md`](../../../DESIGN.md#shapes)).
- A poster's `alt` is the show title, which is data. A decorative image has an empty `alt`.
- Player controls name their state ("Pause", "Subtitles, on"). The seek bar has a text
  value ("12 minutes 4 seconds of 23 minutes 40 seconds").
- Toasts, download milestones, "Searching…" and "3 results" are announced through polite
  live regions, errors through assertive ones. These are strings too.

## Wording

Source: [`DESIGN.md`](../../../DESIGN.md#voice--content-strategy); for errors, also
[10](../../../docs/10-errors-and-recovery.md#principles).

- Plain words: "player", "episode", "show", "download". Never "backend", "resolve",
  "IPC" or "manifest" in the UI. The Engine page may say "ani-cli" and "engine".
- Sentence case and no all-caps labels ([Typography](../../../DESIGN.md#typography)).
  No exclamation marks. No jokes in errors.
- Buttons are verbs: "Play", "Download 21", "Keep mine". Never "OK" where a verb fits.
- Numbers are specific: "12 min left", "3 already downloaded".
- "Sub" and "Dub" are accepted terms and stay as they are.
- Never promise what Moonreel does not control: not "always available", not "free".
- An empty state says what goes there and offers one way to fill it.
- An error says what happened, what it means and what to do. No raw exit codes, no stack
  traces, no "Error: undefined". In a form it names the field and gives a plain-language
  reason and a suggestion (14, Accessibility).
- **Never name or link the source site** in a value, a key or a translator note. Write
  "the source" ([`AGENTS.md`](../../../AGENTS.md#rules-that-hold-for-every-task), G28).
  The provider-key exception does not reach `src/locales/`.
- Facts about one thing are separate elements with space between them, not one string
  with dots or other separator characters (G68).
- `deslop-ui` (pinned from outside) keeps text down to what the user needs. It prefers
  logos to brand names, where
  [13](../../../docs/13-legal-and-distribution.md#names-and-marks) allows service names as
  plain text only. The documents win (D18).

## Other languages

Source: [14](../../../docs/14-i18n-and-accessibility.md#adding-a-language).

1. Copy `src/locales/en/` to `src/locales/<tag>/` and translate the values. Keep every
   key and placeholder as in `en`; add the plural forms the language needs.
2. Add the entry to `languages.json`.
3. Run `npm run i18n:check`. It writes the completeness value.
4. The last documented step is a pull request. An agent opens none without
   explicit instruction ([`AGENTS.md`](../../../AGENTS.md#rules-that-hold-for-every-task)).

| Rule | Source |
|---|---|
| Machine translation is accepted only if the submitter reads the language and has reviewed it | [14](../../../docs/14-i18n-and-accessibility.md#adding-a-language) |
| The picker lists only languages at 90 % completeness or more; a "Show incomplete translations" toggle reveals the rest | [14](../../../docs/14-i18n-and-accessibility.md#choosing-the-language) |
| Text may be 40 % longer than English. Nothing is sized to English text; buttons grow. Layout fixes belong to `moonreel-ui` | [14](../../../docs/14-i18n-and-accessibility.md#layout-for-other-languages) |
| Manrope covers Latin, Cyrillic and Greek. Other scripts fall back to system fonts through the font stack in `DESIGN.md` | [14](../../../docs/14-i18n-and-accessibility.md#layout-for-other-languages), [Typography](../../../DESIGN.md#typography) |
| `npm run i18n:pseudo` generates `en-XA` (accented, 40 % longer, in brackets), selectable in development builds, to spot hard-coded strings and truncation | [14](../../../docs/14-i18n-and-accessibility.md#tooling) |
| Right-to-left is not tested for 1.0. Use CSS logical properties (`margin-inline-start`, Tailwind `ms-*`, `ps-*`) so that it can be added later | [14](../../../docs/14-i18n-and-accessibility.md#layout-for-other-languages) |
| A language may supply its own on-screen keyboard layout in `src/locales/<tag>/keyboard.json`; the fallback is the Latin layout | [14](../../../docs/14-i18n-and-accessibility.md#on-screen-keyboard) |
| `break-ui` (pinned from outside) is a review step after a component or screen works: it hunts for what breaks, long text included. Its data switch lives in the gallery and the mock fixtures, never in a release build. A project skill wins where the two disagree | D18, G49 |

## Checks

Run each once, after the last edit
([19](../../../docs/19-stack.md#checks-before-a-change-is-done)).

| Changed | Run | What it catches |
|---|---|---|
| `src/locales/` | `npm run i18n:check` | Fails if a language has a key `en` lacks, if placeholders differ from `en`, or if `en` has a key no source file uses. Writes completeness into `languages.json`. Runs in CI ([14](../../../docs/14-i18n-and-accessibility.md#tooling)) |
| `src/` (the locale files are in it) | `npm run lint`, `npm run typecheck`, `npm test`, `npm run format:check` | The lint rule rejects literal text. A test renders each screen with the pseudo-locale and fails on any visible string that is not bracketed ([15](../../../docs/15-testing.md#frontend)) |
