// SPDX-License-Identifier: GPL-3.0-or-later
// The flows of docs/15-testing.md, End-to-end, as scripts/e2e.mjs runs them. A step says what has
// to be seen after it: that a click was sent proves nothing.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { KEY, NAME_OF, openApp, until } from './e2e-driver.mjs';
import { writePack } from './e2e-pack.mjs';
import { makeWorld, serveList } from './e2e-world.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));
const SHOW = 'The Light in the Tower';
/** What the made-up source finds the show under, which is AniList's other title of it. */
const QUERY = 'Tou no Akari';

/** One thing that has to be true in the end, said when it is. */
const see = async (what, ask) => {
  await until(what, ask);
  console.log(`  ok: ${what}`);
};

const at = (app, hash) => app.js('return location.hash === arguments[0]', hash);
const loads = (world) => world.told().filter((command) => command.name === 'loadfile');
/** Where the player was told to start the file of each load, as `start` stood before it. */
const starts = (world) => {
  let start;
  return world.told().flatMap((command) => {
    if (command[0] === 'set_property' && command[1] === 'start') start = command[2];
    return command.name === 'loadfile' ? [start] : [];
  });
};
/** Whether the player was given this command, as a list of its words. */
const wasTold = (world, ...words) => world.told().some((command) => JSON.stringify(command) === JSON.stringify(words));
const bar = (app) => app.js(`return document.querySelector('[aria-label="Now playing"]') !== null`);
/** The bar of a player that Moonreel can steer, once it plays. */
const playing = (app) =>
  see('the bar steers the player', () =>
    app.js(`return document.querySelector('[aria-label="Now playing"] [aria-label="Pause"]') !== null`),
  );
const gone = (app) => see('the player bar is gone', async () => !(await bar(app)));

/** The row of an episode on a show page. */
const EPISODE_ROW = `return [...document.querySelectorAll('button')].find((one) =>
  [...one.querySelectorAll('.sr-only')].some((part) => part.textContent === 'Episode ' + arguments[0])) ?? null`;
const pressEpisode = (app, number) => app.click(`the row of episode ${number}`, EPISODE_ROW, [number]);
const rowSays = (app, number, word) =>
  app.js(
    `const row = (() => { ${EPISODE_ROW} })();
    return Boolean(row && [...row.querySelectorAll('.sr-only')].some((part) => part.textContent === arguments[1]))`,
    number,
    word,
  );

/** For a flow that is not about the setup: the host records it as done, and the page is read anew. */
async function skipSetup(app) {
  await app.invoke('setup_accept_notice');
  await app.invoke('setup_finish', { anicliOffered: false });
  await app.reload();
  await see('the app after the setup', () => app.js(`return document.querySelector('[role=search] input') !== null`));
}

const searchFor = (app, text) => app.type('[role=search] input', text, KEY.enter);

/** The results of this search have the screen: what stood there before is gone. */
const resultsFor = (app, query) =>
  see(`the results for "${query}"`, () =>
    app.js(`return document.querySelector('h1')?.innerText === 'Results for “' + arguments[0] + '”'`, query),
  );
/** A screen has taken the focus to its heading, so that it cannot take it from a key press later. */
const headingHasFocus = (app) =>
  see('the focus is on the heading', () => app.js(`return document.activeElement?.tagName === 'H1'`));

/** From any screen to the page of the made-up show, by the search field. */
async function openShow(app) {
  await searchFor(app, QUERY);
  await resultsFor(app, QUERY);
  // A result is named by what AniList calls it, once it has been matched.
  await app.press(SHOW);
  await see('the page of the show', () =>
    app.js(`return document.querySelector('h1')?.innerText === arguments[0]`, SHOW),
  );
  await see('its three episodes', () => app.js(`return Boolean((() => { ${EPISODE_ROW} })())`, 3));
}

async function firstRun({ app, world }) {
  await app.sees('Moonreel hosts no video.');
  await app.press('I understand that the streams come from a third-party site that Moonreel does not control.');
  await see('the notice is ticked', () =>
    app.js(`return document.querySelector('[role=checkbox]').getAttribute('aria-checked') === 'true'`),
  );
  await app.press('Continue');
  await app.sees('What Moonreel needs');
  await app.press('Continue');
  await app.sees('Checking that it works');
  await app.sees('It works.');
  await app.press('Finish');
  await see('Home', () => at(app, '#/'));
  await see('the featured show on Home', () =>
    app.js(`return document.querySelector('main h2')?.innerText === arguments[0]`, SHOW),
  );
  const { setup } = await app.invoke('app_bootstrap');
  await see('the setup is recorded', () => setup.completed && setup.notice_accepted);
  await see('nothing was played', () => world.told().length === 0);
}

async function watch({ app, world }) {
  await skipSetup(app);
  await openShow(app);
  await pressEpisode(app, 1);
  await playing(app);
  await see('the player is told to load the clip', () => loads(world).length === 1);
  const [load] = loads(world);
  await see('from its beginning', () => load.url === world.served.url && starts(world)[0] === 'none');
  await see('its own keys are bound before that', () => {
    const names = world.told().map((command) => command.name ?? command[0]);
    return names.indexOf('keybind') >= 0 && names.indexOf('keybind') < names.indexOf('loadfile');
  });
  // To the end of the bar, past the share that counts as watched.
  await see('the seek bar has the focus', () =>
    app.js(`const seek = document.querySelector('[aria-label="Now playing"] input[type=range]');
      seek?.focus();
      return seek !== null && document.activeElement === seek`),
  );
  await app.keys(KEY.end);
  await see('the player is told to seek to the end', () => wasTold(world, 'seek', 100, 'absolute'));
  await see('the episode is watched', () => rowSays(app, 1, 'Watched'));
  await app.press('Stop');
  await gone(app);

  await app.press('Watchlist');
  await app.sees(SHOW);
  await app.sees('1 / 3');
  await app.press('History');
  await see('History', () => at(app, '#/history'));
  await app.sees('Episode 1');
  console.log('  ok: the show is in the library');
}

async function resume({ app, world }) {
  await skipSetup(app);
  await openShow(app);
  await pressEpisode(app, 2);
  await playing(app);
  await see('the player plays it', () => loads(world).length === 1);
  await app.invoke('player_command', { command: { seek_to: 50 } });
  await app.sees('00:50');
  await app.press('Stop');
  await gone(app);

  await app.press('Home');
  await app.press('Continue episode 2');
  await see('Home goes on from the saved position', () => starts(world)[1] === '50');
  await app.invoke('player_command', { command: { seek_to: 60 } });
  await app.sees('01:00');
  await app.press('Stop');
  await gone(app);

  await openShow(app);
  await pressEpisode(app, 2);
  await app.sees('Resume from 01:00?');
  await see('nothing plays before the answer', () => loads(world).length === 2);
  await app.press('Resume');
  await see('the show page goes on from the saved position', () => starts(world)[2] === '60');
}

async function download({ app, world }) {
  await skipSetup(app);
  await openShow(app);
  await app.press('Select');
  for (const number of [1, 2]) {
    await pressEpisode(app, number);
    await see(`episode ${number} is chosen`, () =>
      app.js(`return (() => { ${EPISODE_ROW} })().getAttribute('aria-checked') === 'true'`, number),
    );
  }
  await app.press('Download…');
  await app.sees('Selected (2)');
  await app.press('Download 2');
  await app.sees('2 episodes added to downloads.');

  const names = [1, 2].map((number) => path.join(SHOW, `${SHOW} Episode ${number}.mp4`));
  const files = () =>
    fs
      .readdirSync(world.data, { recursive: true })
      .filter((name) => name.endsWith('.mp4') && !name.includes('.moonreel-tmp'))
      .sort();
  await see('both files are there, named after the show', () => {
    const found = files();
    return found.length === 2 && names.every((name, index) => found[index].endsWith(name));
  });

  // Nothing answers from here on: what plays now plays from this computer.
  world.served.close();
  await app.press('Downloads');
  await app.press('Library');
  await see('the Library tab', () => at(app, '#/downloads/library'));
  await app.sees(SHOW);
  await app.sees('2 episodes');
  await app.click(
    'the file of episode 2',
    `return [...document.querySelectorAll('[data-file] button')].find((one) => one.innerText.includes('Episode 2')) ?? null`,
  );
  const file = path.join(world.data, files()[1]);
  await see('the player is given the file', () => loads(world).at(-1)?.url === file);
}

async function engine({ app, world, list, folder }) {
  await skipSetup(app);
  await see('the list of engine packs was asked for', () => list.asked.length > 0);
  // Three failed operations of two shows call the engine broken.
  for (const [place, query] of ['one', 'two', 'one more'].entries()) {
    await searchFor(app, query);
    await resultsFor(app, query);
    await see(`search ${place + 1} fails`, () =>
      app.js(`return [...document.querySelectorAll('main button')].some((one) => one.innerText.trim() === 'Retry')`),
    );
  }
  await app.sees('The source may have changed');
  console.log('  ok: the banner appears');

  const id = '9.9.9-e2e-2';
  list.offer(id, writePack(root, 'ok', path.join(folder, 'offered'), world.served.url));
  await app.press('Engine page');
  await app.press('Check now');
  await app.sees('Engine updated');
  await see('the pack of the list is in use', async () => (await app.invoke('engine_status')).pack === id);
  await see('the banner is gone', () =>
    app.js(`return !document.body.innerText.includes('The source may have changed')`),
  );
  await searchFor(app, QUERY);
  await resultsFor(app, QUERY);
  await app.sees(SHOW);
  console.log('  ok: a search finds the show again');
}

/** Moves the focus with Tab, or back with Shift and Tab, until it is on a control of this name. */
async function focusOn(app, name, { back = false } = {}) {
  const passed = [];
  for (let step = 0; step < 80; step++) {
    const now = await app.focused();
    if (now === name || (name instanceof RegExp && name.test(now))) return now;
    passed.push(now);
    await app.keys(...(back ? [KEY.shift] : []), KEY.tab);
  }
  throw new Error(`the keyboard does not reach "${name}", only ${[...new Set(passed)].join(' | ')}`);
}

async function keyboard({ app, world }) {
  await skipSetup(app);
  // From left to right, as Tab goes through the bar.
  const pages = [
    ['Home', '#/'],
    ['Browse', '#/browse'],
    ['Watchlist', '#/watchlist'],
    ['Downloads', '#/downloads/queue'],
    ['History', '#/history'],
    ['Settings', '#/settings/general'],
  ];
  for (const [name, hash] of pages) {
    // The heading of a page has the focus, and the bar stands before it.
    await focusOn(app, name, { back: true });
    await app.keys(KEY.enter);
    await see(
      `${name}, by Tab and Enter`,
      async () =>
        (await at(app, hash)) &&
        app.js(
          `${NAME_OF} return [...document.querySelectorAll('nav [aria-current=page]')].some((one) => nameOf(one) === arguments[0])`,
          name,
        ),
    );
    await headingHasFocus(app);
  }
  await app.keys(KEY.control, '2');
  await see('Browse, by Ctrl and 2', () => at(app, '#/browse'));
  await headingHasFocus(app);

  await focusOn(app, 'Search', { back: true });
  await app.write(QUERY, KEY.enter);
  await resultsFor(app, QUERY);
  await app.sees(SHOW);
  await headingHasFocus(app);
  await focusOn(app, SHOW);
  await app.keys(KEY.enter);
  await see('the page of the show', () => app.js(`return Boolean((() => { ${EPISODE_ROW} })())`, 1));
  await headingHasFocus(app);
  await focusOn(app, /Episode 1\b/);
  await app.keys(KEY.enter);
  await playing(app);
  await see('an episode plays', () => loads(world).length === 1);

  await focusOn(app, 'Pause');
  await app.keys(KEY.enter);
  await see('Pause reaches the player', () => wasTold(world, 'set_property', 'pause', true));
  await focusOn(app, 'Seek');
  await app.keys(KEY.right);
  await see('the arrow keys seek', () => world.told().some((command) => command[0] === 'seek'));
  await focusOn(app, 'Next episode');
  await app.keys(KEY.space);
  await see('Next loads the next episode', () => loads(world).length === 2);
  await focusOn(app, 'Stop');
  await app.keys(KEY.enter);
  await gone(app);
}

export const FLOWS = {
  'first-run': { run: firstRun },
  watch: { run: watch },
  resume: { run: resume },
  download: { run: download },
  // The pack it starts with fails every search, and the signed list has the cure.
  engine: { run: engine, scenario: 'no-marker', hasList: true },
  keyboard: { run: keyboard },
};

/** Runs one flow against a built app, inside the window system that has its own `folder`. */
export async function runFlow(name, programs, folder) {
  const { run, scenario, hasList } = FLOWS[name];
  const world = await makeWorld(folder, programs, scenario);
  const list = hasList ? await serveList() : undefined;
  const app = await openApp(programs.app, { ...world.env, ...list?.env }, folder);
  try {
    await run({ app, world, list, folder });
  } catch (error) {
    await app.picture('failure').catch(() => undefined);
    console.log('The player was told:', JSON.stringify(world.told().slice(-12)));
    throw error;
  }
  await app.close();
}
