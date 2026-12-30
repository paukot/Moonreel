// SPDX-License-Identifier: GPL-3.0-or-later
// The flows of docs/15-testing.md, End-to-end, as scripts/e2e.mjs runs them. A step says what has
// to be seen after it: that a click was sent proves nothing.
import { spawn } from 'node:child_process';
import { KEY, NAME_OF, openApp, until } from './e2e-driver.mjs';
import { SHOWS } from './e2e-services.mjs';
import { makeWorld } from './e2e-world.mjs';

/** One thing that has to be true in the end, said when it is. */
const see = async (what, ask) => {
  const answer = await until(what, ask);
  console.log(`  ok: ${what}`);
  return answer;
};
const sees = (app, text) =>
  see(`"${text}"`, () => app.js('return document.body.innerText.includes(arguments[0])', text));
const at = (app, hash) => see(`the address ${hash}`, () => app.js('return location.hash === arguments[0]', hash));
const heading = (app, text) =>
  see(`the page "${text}"`, () => app.js(`return document.querySelector('h1')?.innerText === arguments[0]`, text));

const CONTROLS = `${NAME_OF} const named = (name, within = document) =>
  [...within.querySelectorAll('button, a, [role=checkbox], [role=tab], [role=menuitem], [role=menuitemradio], [role=menuitemcheckbox], [role=option]')]
    .filter((one) => nameOf(one) === name && one.getClientRects().length > 0);`;
/** Whether a control of this name can be seen. */
const has = (app, name) => app.js(`${CONTROLS} return named(arguments[0]).length > 0`, name);
/** Presses the control of this name in the part of the page under the heading \`part\`. */
const pressIn = (app, part, name) =>
  app.click(
    `a control "${name}" under "${part}"`,
    `${CONTROLS}
      const heading = [...document.querySelectorAll('h2, h3')].find((one) => one.innerText === arguments[0]);
      for (let within = heading; within?.querySelectorAll('h2, h3').length <= 1; within = within.parentElement) {
        const [found] = named(arguments[1], within);
        if (found) return found;
      }
      return null`,
    [part, name],
  );
/** Presses a choice of the menu that is open. */
const choose = (app, name) =>
  app.click(
    `a choice "${name}"`,
    `${CONTROLS} return named(arguments[0]).findLast((one) => /^(menuitem|option)/.test(one.role)) ?? null`,
    [name],
  );

/** For a flow that is not about the setup: the host records it as done and scans the folder. */
async function skipSetup(app) {
  await app.invoke('setup_accept_notice');
  await app.invoke('setup_finish');
  await app.invoke('local_root_add');
  await app.invoke('local_scan');
  await app.reload();
  await see('the shows of the folder on Home', () => has(app, SHOWS.glass.title));
}

async function openShow(app, show) {
  await app.go(`/show/${show.id}`);
  await heading(app, show.title);
}

const FIND_EPISODE = `const row = [...document.querySelectorAll('button')].find((one) =>
  new RegExp('\\\\bEpisode ' + arguments[0] + '\\\\b').test(one.innerText));`;
const pressEpisode = (app, number) => app.click(`episode ${number}`, `${FIND_EPISODE} return row ?? null`, [number]);
/** The show on the list here. Null without one. */
const mine = async (app, one) => (await app.invoke('library_entry', { anilistId: one.id })).entry;
const isWatched = (app, show, number) =>
  see(`episode ${number} is watched`, async () => {
    const entry = await mine(app, show);
    return entry?.progress >= number;
  });

async function firstRun({ app }) {
  await at(app, '#/setup');
  await app.press('I understand that Moonreel plays my local media files and fetches metadata from AniList and Kitsu.');
  await app.press('Continue');
  await sees(app, 'What Moonreel needs');
  await sees(app, 'mpv 0.42.0');
  await app.press('Continue');
  await sees(app, 'Your anime folders');
  await app.press('Add folder');
  await see('the folder is in the list', () => has(app, 'Remove'));
  await app.press('Continue');
  await sees(app, 'Connect an account');
  await app.press('Finish');
  await at(app, '#/');
  const { setup } = await app.invoke('app_bootstrap');
  await see('the setup is recorded', () => setup.completed && setup.notice_accepted);

  await see('the row of what is new on disk', () =>
    app.js(`return [...document.querySelectorAll('h2')].some((one) => one.innerText.startsWith('New on disk'))`),
  );
  await app.hover(
    'the card of a show',
    `${CONTROLS} return named(arguments[0])[1] ?? named(arguments[0])[0] ?? null`,
    SHOWS.glass.title,
  );
  await see('its preview', () => app.js(`return document.body.innerText.includes(arguments[0])`, SHOWS.glass.about));
  await app.press('My Library');
  await at(app, '#/library');
  await sees(app, '3 shows');
  await see('every folder has its show', () => has(app, 'Unmatched (0)'));
}

async function browse({ app }) {
  await skipSetup(app);
  await app.press('Browse');
  await at(app, '#/browse');
  await sees(app, '6 shows');
  await app.press('Genre');
  await choose(app, 'Fantasy');
  await app.write(KEY.escape);
  await sees(app, '2 shows');
  await app.press('Sort: Trending');
  await choose(app, 'Highest rated');
  await see('the order', () => has(app, 'Sort: Highest rated'));
  const address = await app.js('return location.hash');
  await app.press(SHOWS.orchard.title);
  await heading(app, SHOWS.orchard.title);
  await app.keys(KEY.alt, KEY.left);
  await at(app, address);
  await sees(app, '2 shows');
  await see('the order is kept', () => has(app, 'Sort: Highest rated'));
}

async function show({ app }) {
  await skipSetup(app);
  await openShow(app, SHOWS.light);
  await sees(app, '3 episodes on disk');
  await see('its episodes', () => app.js(`${FIND_EPISODE} return Boolean(row)`, 3));
  for (const [tab, text] of [
    ['More like this', SHOWS.orchard.title],
    ['Details', 'Studio Lantern'],
    ['Cast and staff', 'Nagi Tomoshibi'],
    ['Related', SHOWS.sequel.title],
  ]) {
    await app.press(tab);
    await sees(app, text);
  }
  await app.press(SHOWS.sequel.title);
  await heading(app, SHOWS.sequel.title);
  await sees(app, 'No local video files matched to this show yet.');
}

const loads = (world) => world.told().filter((command) => command.name === 'loadfile');
/** Whether the player was given this command, as a list of its words. */
const wasTold = (world, ...words) => world.told().some((command) => JSON.stringify(command) === JSON.stringify(words));
const barHas = (app, name) =>
  app.js(
    `${CONTROLS} const bar = document.querySelector('[aria-label="Now playing"]'); return bar !== null && named(arguments[0], bar).length > 0`,
    name,
  );
const noBar = (app) =>
  see('the bar of the player is gone', () =>
    app.js(`return document.querySelector('[aria-label="Now playing"]') === null`),
  );

/** With mpv in a window of its own, for which a made-up one stands in. */
async function ownWindow({ app, world }) {
  await skipSetup(app);
  await app.invoke('settings_set', { key: 'playback.default_backend', value: 'mpv' });
  await app.reload();
  await openShow(app, SHOWS.light);
  await pressEpisode(app, 1);
  await see('the bar steers the player', () => barHas(app, 'Pause'));
  await see('the player is told to load the file', () => loads(world)[0]?.url.endsWith('Tower - 01 [360p].mkv'));
  await app.press('Pause');
  await see('Pause reaches the player', () => wasTold(world, 'set_property', 'pause', true));
  await app.invoke('player_command', { command: { seek_to: 95 } });
  await isWatched(app, SHOWS.light, 1);
  await app.press('Next episode');
  await see('the next file is loaded', () => loads(world)[1]?.url.endsWith('Tower - 02 [360p].mkv'));
  await app.invoke('player_command', { command: { seek_to: 50 } });
  await sees(app, '00:50');
  await app.press('Stop');
  await noBar(app);

  await app.press('Home');
  await app.press('Resume episode 2');
  await see('it goes on from there', () => loads(world).length === 3 && wasTold(world, 'set_property', 'start', '50'));
  // The made-up player begins near the start all the same.
  await app.invoke('player_command', { command: { seek_to: 50 } });
  await sees(app, '00:50');
  await app.press('Stop');
  await noBar(app);
  await openShow(app, SHOWS.light);
  await pressEpisode(app, 2);
  await sees(app, 'Resume from 00:50?');
  await see('nothing plays before the answer', () => loads(world).length === 3);
  await app.press('Start over');
  await see('it begins anew', () => loads(world).length === 4);
  await app.press('Stop');
  await noBar(app);
  await app.press('History');
  await at(app, '#/history');
  await sees(app, SHOWS.light.title);
}

const snapshot = (app) => app.invoke('player_state');
const plays = (app, number) =>
  see(`episode ${number} plays`, async () => {
    const now = await snapshot(app);
    return now?.episode === number && now.state === 'playing' && now.position > 0;
  });

/** With mpv in Moonreel's own window: the real one, and real files. */
async function inWindow({ app }) {
  await skipSetup(app);
  await openShow(app, SHOWS.glass);
  await app.press('Play Ep 1');
  await at(app, '#/watch');
  await plays(app, '1');
  await app.invoke('player_command', { command: { seek_to: 11 } });
  await see('the next episode is offered', () =>
    app.js(`return document.querySelector('section[aria-label="Up next"]') !== null`),
  );
  await app.press('Play now');
  await plays(app, '2');
  await app.invoke('player_command', { command: { seek_to: 11 } });
  await sees(app, 'You watched Episode 2.');
  await see('it can be rated', () => has(app, 'Rate it'));
  await isWatched(app, SHOWS.glass, 2);
  await see('the show is completed', async () => (await mine(app, SHOWS.glass)).status === 'completed');
}

/** Signs in to both services as a person does in the browser. */
async function signIn({ app, world, programs }) {
  await app.go('/settings/trackers');
  await app.press('Sign in with AniList');
  const anilist = await see('the page of AniList is opened', () => world.opened()[0]);
  if (anilist.origin !== 'https://anilist.co') throw new Error(`AniList is not at ${anilist.origin}`);
  // The desktop hands the link to the program, which is running already.
  const token = `moonreel://auth/anilist#access_token=made-up&token_type=Bearer&state=${anilist.searchParams.get('state')}`;
  spawn(programs.app, [token], { env: { ...process.env, ...world.env }, stdio: 'ignore' });
  await sees(app, 'Signed in as LanternWatcher');
  await app.press('Sign in with MyAnimeList');
  const mal = await see('the page of MyAnimeList is opened', () => world.opened()[1]);
  if (mal.origin !== 'https://myanimelist.net') throw new Error(`MyAnimeList is not at ${mal.origin}`);
  const back = new URL(mal.searchParams.get('redirect_uri'));
  back.search = new URLSearchParams({ code: 'made-up-code', state: mal.searchParams.get('state') });
  const page = await (await fetch(back)).text();
  await see('the browser is told that it is done', () => page.includes('<h1>') && !page.includes('<h1></h1>'));
  await sees(app, 'Signed in as KeeperOfLists');
}

/** Changes the episodes and saves, in the dialog of the show page. */
async function editEpisodes(app, one, number) {
  await openShow(app, one);
  await app.click(
    'the menu of the list',
    `return [...document.querySelectorAll('main button[aria-haspopup=menu]')].find((one) => /^(Watching|Planning|Completed|Paused|Dropped)/.test(one.innerText.trim())) ?? null`,
  );
  await choose(app, 'Edit list entry…');
  await app.type('[role=dialog] input[type=number]', String(number));
  await app.press('Save');
  await see(`${number} episodes here`, async () => (await mine(app, one)).progress === number);
}
async function syncBoth(app) {
  for (const tracker of ['anilist', 'mal']) await app.invoke('trackers_sync_now', { tracker });
}
async function removeFromList(app, one, { everywhere }) {
  await openShow(app, one);
  await app.click(
    'the menu of the list',
    `return [...document.querySelectorAll('main button[aria-haspopup=menu]')].find((one) => /^(Watching|Planning|Completed|Paused|Dropped)/.test(one.innerText.trim())) ?? null`,
  );
  await choose(app, 'Remove from My List');
  await sees(app, 'Remove from My List?');
  if (everywhere) await app.press('Also remove it from AniList and MyAnimeList');
  await app.press('Remove from My List');
  await see('it is off the list here', async () => (await mine(app, one)) === null);
}

async function sync(run) {
  const { app, world } = run;
  const { anilist, mal } = world.services.lists;
  const { light, orchard, comet, film } = SHOWS;
  anilist.put(orchard, { status: 'CURRENT', progress: 4, score: 70 });
  anilist.put(film, { status: 'PLANNING' });
  mal.put(comet, { status: 'watching', num_episodes_watched: 5 });
  await skipSetup(app);
  await app.invoke('library_set_entry', { anilistId: light.id, patch: { status: 'watching', progress: 1 } });
  await signIn(run);
  await see(
    'nothing is sent before the user agrees',
    () => !anilist.entries.has(light.id) && !mal.entries.has(light.idMal),
  );
  for (const service of ['AniList', 'MyAnimeList']) {
    await pressIn(app, service, 'Merge the lists');
    await see(
      `the first sync with ${service} is over`,
      async () =>
        (await app.invoke('trackers_status')).find((one) => one.tracker === (service === 'AniList' ? 'anilist' : 'mal'))
          .last_synced_at !== null,
    );
  }
  await see(
    'what was here is on both',
    () => anilist.entries.get(light.id)?.progress === 1 && mal.entries.get(light.idMal)?.num_episodes_watched === 1,
  );
  await see(
    'what was on each is here',
    async () => (await mine(app, orchard))?.progress === 4 && (await mine(app, comet))?.progress === 5,
  );
  await see(
    'and goes on to the other',
    () => anilist.entries.get(comet.id)?.progress === 5 && mal.entries.get(orchard.idMal)?.num_episodes_watched === 4,
  );

  await editEpisodes(app, light, 2);
  await see(
    'an edit here reaches both',
    () => anilist.entries.get(light.id).progress === 2 && mal.entries.get(light.idMal).num_episodes_watched === 2,
  );

  anilist.put(orchard, { progress: 6 });
  await syncBoth(app);
  await see('an edit there arrives here', async () => (await mine(app, orchard)).progress === 6);
  await see('and goes on to the other', () => mal.entries.get(orchard.idMal).num_episodes_watched === 6);

  // Both sides are changed before either hears of the other.
  for (const [button, ours, theirs, score] of [
    ['Keep mine', 90, 30, 90],
    ['Keep AniList’s', 80, 40, 40],
  ]) {
    await app.invoke('library_set_entry', { anilistId: orchard.id, patch: { score: ours } });
    anilist.put(orchard, { score: theirs });
    await app.invoke('trackers_sync_now', { tracker: 'anilist' });
    await app.go('/settings/trackers');
    await sees(app, 'Sync conflicts');
    await app.press(button);
    await see(
      `"${button}" settles it`,
      async () => (await mine(app, orchard)).score === score && anilist.entries.get(orchard.id).score === score,
    );
    await see('no conflict is left', async () => (await app.invoke('trackers_conflicts_list')).length === 0);
  }

  await removeFromList(app, comet, { everywhere: false });
  await syncBoth(app);
  await see(
    'it stays on both services, and away here',
    async () => anilist.entries.has(comet.id) && mal.entries.has(comet.idMal) && (await mine(app, comet)) === null,
  );
  await removeFromList(app, light, { everywhere: true });
  await see('it is removed everywhere', () => !anilist.entries.has(light.id) && !mal.entries.has(light.idMal));
}

/** Moves the focus with the keys, until it is on a control of this name. */
async function focusOn(app, name, ...keys) {
  const passed = [];
  for (let step = 0; step < 40; step++) {
    const now = await app.focused();
    if (now === name) return;
    passed.push(now);
    await app.keys(...keys);
  }
  throw new Error(`the keys do not reach "${name}", only ${[...new Set(passed)].join(' | ')}`);
}

async function keyboard({ app }) {
  await skipSetup(app);
  await app.keys(KEY.control, '2');
  await at(app, '#/library');
  await see('the heading has the focus', async () => (await app.focused()) === 'My Library');
  await focusOn(app, SHOWS.glass.title, KEY.tab);
  await app.keys(KEY.right);
  await see('an arrow goes to the card beside it', async () => (await app.focused()) === SHOWS.film.title);
  await app.keys(KEY.enter);
  await heading(app, SHOWS.film.title);
  await app.keys(KEY.alt, KEY.left);
  await at(app, '#/library');
  await app.keys(KEY.control, 'k');
  await see('the search is open', () =>
    app.js(
      `return document.activeElement?.matches('input') && document.activeElement.closest('[role=dialog]') !== null`,
    ),
  );
  await app.write('orchard');
  await sees(app, SHOWS.orchard.title);
  await app.keys(KEY.down);
  await app.keys(KEY.enter);
  await heading(app, SHOWS.orchard.title);
}

export const FLOWS = {
  'first-run': firstRun,
  browse,
  show,
  'own-window': ownWindow,
  'in-window': inWindow,
  sync,
  keyboard,
};

/** Runs one flow against a built app, inside the window system that has its own `folder`. */
export async function runFlow(name, programs, folder) {
  const world = await makeWorld(folder, programs);
  const app = await openApp(programs.app, world.env, folder);
  try {
    await FLOWS[name]({ app, world, programs });
  } catch (error) {
    await app.picture('failure').catch(() => undefined);
    console.log('The player was told:', JSON.stringify(world.told().slice(-12)));
    throw error;
  }
  await app.close();
  await see('no file of the user was touched', () => world.isUntouched());
}
