#!/usr/bin/env node
// SPDX-License-Identifier: GPL-3.0-or-later
// Measures a built app with a library of 2,000 made-up shows against the budgets of
// docs/15-testing.md, Performance checks: on Linux, off the screen and without a network, by way
// of scripts/e2e-driver.mjs.
//
//   npm run perf:build
//   npm run perf [-- --starts N]
//
// Ends with an error only when a budget marked as gated is not met: the ones that count, and so
// come out the same on every machine. What a run wrote stays in target/perf/run/.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { largeSeason, largeShows, largeTrending } from '../src/api/mocks/large.ts';
import { isOffScreen, openApp, running, runOffScreen, until } from './e2e-driver.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));
const self = fileURLToPath(import.meta.url);
const kept = path.join(root, 'target/perf');
const program = path.join(kept, 'moonreel');

/** Fast for a wheel, and slow enough to look at what goes by. */
const PIXELS_PER_SECOND = 3_000;
const SCROLL_S = 5;
const IDLE_S = 10;
/** What a start leaves to do is done by then. */
const SETTLE_S = 5;
const PICTURES = 24;
/** How often the main screens are walked through. What only grows shows after that. */
const ROUNDS = 10;
const CLIP_S = 60;
/** What the video is played for. Only this one is there. */
const PLAYED = 1;

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const sha256 = (text) => createHash('sha256').update(text).digest('hex');
const median = (numbers) => numbers.toSorted((a, b) => a - b)[Math.floor(numbers.length / 2)];

/** Takes the built program aside, and refuses one that would open the user's own data. */
function takeProgram() {
  const built = path.join(process.env.CARGO_TARGET_DIR ?? path.join(root, 'target'), 'release/moonreel');
  if (!fs.existsSync(built)) throw new Error(`there is no ${built}. Run \`npm run perf:build\` first.`);
  if (!fs.readFileSync(built).includes('MOONREEL_E2E_DATA_DIR')) {
    throw new Error(`${built} is not a build for testing. Run \`npm run perf:build\` again.`);
  }
  fs.mkdirSync(kept, { recursive: true });
  fs.copyFileSync(built, program, fs.constants.COPYFILE_FICLONE);
}

const cover = (show) => `https://s4.anilist.co/perf/cover-${show.anilist_id}.jpg`;
const banner = (show) => `https://s4.anilist.co/perf/banner-${show.anilist_id}.jpg`;

/** A show as AniList's lists give it. */
const media = (show) => ({
  id: show.anilist_id,
  idMal: null,
  title: { romaji: show.title, english: show.title, native: null },
  synonyms: [],
  format: show.format,
  status: show.status,
  episodes: show.episodes_total,
  duration: 24,
  season: show.season,
  seasonYear: show.season_year,
  averageScore: show.score,
  genres: show.genres,
  coverImage: { large: cover(show), extraLarge: cover(show), color: show.cover_color },
  nextAiringEpisode: show.next_airing_at && { episode: show.next_airing_episode, airingAt: show.next_airing_at },
  isAdult: false,
  bannerImage: banner(show),
  description: show.synopsis,
});

/** What AniList gives under each name that a row of Home is asked for by (`crates/catalog/src/anilist/lists.rs`). */
function lists(shows, query, variables) {
  const page = (some) => ({ media: some.map(media) });
  // Only a show that is planned, or on no list, stands in the rows that name something new.
  const planned = shows.filter((show) => show.list === 'planning');
  const anime = (show) => ({ type: 'ANIME', ...media(show) });
  const answer = {
    trending: () => page(largeTrending(shows)),
    season: () => page(largeSeason(shows)),
    popular: () => page(shows.slice(100, 120)),
    upcoming: () => page(shows.slice(120, 140)),
    genre: (alias) => page(shows.filter((show) => show.genres.includes(variables[alias])).slice(0, 20)),
    because: () => ({
      media: [
        { recommendations: { nodes: planned.slice(0, 20).map((show) => ({ mediaRecommendation: anime(show) })) } },
      ],
    }),
    sequels: (alias) => ({
      media: variables[alias].slice(0, 20).map((id, at) => ({
        id,
        relations: { edges: [{ relationType: 'SEQUEL', node: anime(planned[at]) }] },
      })),
    }),
    airing: () => ({
      airingSchedules: planned.slice(0, 10).map((show) => ({
        episode: 1,
        airingAt: variables.airingFrom + 3_600,
        media: media(show),
      })),
    }),
  };
  const names = [...query.matchAll(/(\w+): Page\(/g)].map(([, alias]) => alias);
  return Object.fromEntries(names.map((alias) => [alias, answer[alias.replace(/\d+$/, '')]?.(alias)]));
}

/**
 * An AniList of the made-up shows. `asked` counts what it has answered. It answers nothing until
 * it is let to: `openApp` may start the app twice, and the first of them must not fill the cache.
 */
async function serveAnilist(shows) {
  const state = { asked: 0 };
  let answers = Promise.withResolvers();
  const server = http.createServer(async (request, response) => {
    let body = '';
    for await (const part of request) body += part;
    await answers.promise;
    if (request.socket.destroyed) return;
    state.asked += 1;
    const { query, variables } = JSON.parse(body || '{"query":""}');
    const data = lists(shows, query, variables ?? {});
    if (query.includes('pageInfo') && variables.perPage) {
      const end = variables.page * variables.perPage;
      data.Page = {
        pageInfo: { currentPage: variables.page, hasNextPage: end < shows.length, total: shows.length },
        media: shows.slice(end - variables.perPage, end).map(media),
      };
    }
    response.writeHead(200, { 'content-type': 'application/json' });
    response.end(JSON.stringify({ data }));
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  return Object.assign(state, {
    address: `127.0.0.1:${server.address().port}`,
    wait: () => {
      answers = Promise.withResolvers();
    },
    answer: () => answers.resolve(),
  });
}

/** Pictures about as large, in bytes, as those of AniList. */
function makePictures(folder, name, size) {
  return Array.from({ length: PICTURES }, (_, at) => {
    const file = path.join(folder, `${name}-${at}.jpg`);
    const drawn = `gradients=size=${size}:seed=${at + 1}:nb_colors=6:duration=1,format=yuvj420p,noise=c0s=16`;
    execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', drawn, '-frames:v', '1', '-q:v', '4', file]);
    return file;
  });
}

/** A video as large as most, since what a player keeps goes by the size of a picture. */
function makeClip(folder) {
  const clip = path.join(folder, 'clip.mkv');
  const made = `testsrc2=size=1920x1080:rate=24:duration=${CLIP_S}`;
  const encoder = ['-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p'];
  execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', made, ...encoder, clip]);
  return clip;
}

/** Fills the database that the app has made, and its picture cache. */
function fill(data, folder, shows) {
  const database = new DatabaseSync(path.join(data, 'moonreel.db'));
  const now = Math.floor(Date.now() / 1000);
  const put = (table, row) => {
    const names = Object.keys(row);
    const sql = `INSERT INTO ${table} (${names.join(', ')}) VALUES (${names.map(() => '?').join(', ')})`;
    database.prepare(sql).run(...Object.values(row));
  };
  const picture = (key, url, from) => {
    const name = sha256(url);
    const file = `${name.slice(0, 2)}/${name}`;
    fs.mkdirSync(path.join(data, 'cache/images', name.slice(0, 2)), { recursive: true });
    fs.linkSync(from, path.join(data, 'cache/images', file));
    put('images', { key, url, file, bytes: fs.statSync(from).size, fetched_at: now, last_used_at: now });
  };
  const covers = makePictures(folder, 'cover', '460x650');
  const banners = makePictures(folder, 'banner', '1900x400');
  const clip = makeClip(folder);

  database.exec('BEGIN; PRAGMA defer_foreign_keys = ON');
  const settings = {
    // A gamepad of this machine would steer the page.
    'ui.controller_mode': 'off',
    'setup.completed': true,
    'setup.notice_accepted_at': now,
    // The folder is made up, and so nothing in it is there.
    'library.auto_scan_on_startup': false,
    'library.watch_folders': false,
  };
  for (const [key, value] of Object.entries(settings)) {
    database.prepare('INSERT OR REPLACE INTO settings (key, value) VALUES (?, ?)').run(key, JSON.stringify(value));
  }
  put('library_roots', { id: 1, path: '/made-up/Anime', label: 'Anime', enabled: 1, last_scanned_at: now });
  for (const show of shows) {
    const id = show.anilist_id;
    const at = now - show.added;
    put('shows', {
      anilist_id: id,
      title_romaji: show.title,
      title_english: show.title,
      format: show.format,
      status: show.status,
      episodes_total: show.episodes_total,
      duration_min: 24,
      season: show.season,
      season_year: show.season_year,
      genres: JSON.stringify(show.genres),
      score: show.score,
      synopsis: show.synopsis,
      cover_url: cover(show),
      cover_url_extra_large: cover(show),
      cover_color: show.cover_color,
      banner_url: banner(show),
      next_airing_episode: show.next_airing_episode,
      next_airing_at: show.next_airing_at,
      fetched_at: now,
      seen_at: now,
      detail_level: 3,
    });
    picture(`cover:${id}`, cover(show), covers[id % PICTURES]);
    // Only what the top of Home can ask for: all of them would not fit into the cache's limit.
    if (show.list === 'watching' || id <= PICTURES) picture(`banner:${id}`, banner(show), banners[id % PICTURES]);
    put('library_entries', {
      anilist_id: id,
      status: show.list,
      progress: show.progress,
      score: show.score,
      created_at: at,
      updated_at: at,
    });
    if (show.list === 'watching') {
      const episode = show.progress + 1;
      put('watch_progress', {
        anilist_id: id,
        episode: String(episode),
        episode_sort: episode,
        position_s: 300,
        duration_s: 1_440,
        updated_at: now - id,
      });
      // What the rows of the taste go by.
      for (let watched = 1; watched <= show.progress; watched += 1) {
        put('watch_progress', {
          anilist_id: id,
          episode: String(watched),
          episode_sort: watched,
          watched: 1,
          watched_at: now - id,
          updated_at: now - id,
        });
      }
    }
    put('local_groups', {
      id,
      root_id: 1,
      rel_path: show.title,
      parsed_title: show.title,
      inferred_kind: show.format === 'MOVIE' ? 'movie' : 'series',
      anilist_id: id,
      match_status: 'matched',
      updated_at: now,
    });
    for (let episode = 1; episode <= show.episodes_total; episode += 1) {
      put('local_files', {
        group_id: id,
        anilist_id: id,
        path: id === PLAYED && episode === 1 ? clip : `/made-up/Anime/${show.title}/${episode}.mkv`,
        size_bytes: 850_000_000,
        mtime_unix: at,
        episode: String(episode),
        episode_sort: episode,
        kind: show.format === 'MOVIE' ? 'movie' : 'episode',
        added_at: at,
      });
    }
  }
  database.exec('COMMIT');
  database.close();
}

/** In the page: whether all that is in view has come, with its pictures. */
const IS_WHOLE = `const isWhole = () => {
  // The rows further down are skeletons until they come near.
  const inView = (selector) => [...document.querySelector('main').querySelectorAll(selector)].filter((one) => {
    const { top, bottom, left, right } = one.getBoundingClientRect();
    return bottom > 0 && top < innerHeight && right > 0 && left < innerWidth;
  });
  const pictures = inView('img');
  return pictures.length > 0 && pictures.every((one) => one.complete) && inView('[class*=animate-shimmer]').length === 0;
};`;

/** What Home took from the start of the program, in milliseconds. */
async function homeTimes(app, log) {
  const page = await app.later(`${IS_WHOLE}
    const done = arguments[0];
    const painted = [];
    const see = (list) => painted.push(...list.getEntries().filter((one) => one.element?.closest('main')));
    // Text or a picture: a skeleton is neither.
    new PerformanceObserver(see).observe({ type: 'largest-contentful-paint', buffered: true });
    const look = () => {
      if (!isWhole() || painted.length === 0) return requestAnimationFrame(look);
      const at = (time) => performance.timeOrigin + time;
      done({ content: at(painted[0].startTime), usable: at(performance.now()) });
    };
    look();`);
  // The line says when it was written, and how long after the start of the program that was.
  const [, at, ms] = [...log().matchAll(/^(\S+)\s.*the window is shown ms=(\d+)/gm)].at(-1);
  const began = Date.parse(at) - Number(ms);
  return { content: page.content - began, usable: page.usable - began };
}

/** Scrolls what `find` gives evenly, and back again from its end. */
async function scroll(app, find, isSideways = false) {
  const { times, asked } = await app.later(
    `const [isSideways, speed, seconds, done] = arguments;
    const area = (() => { ${find} })();
    const name = isSideways ? 'scrollLeft' : 'scrollTop';
    const end = isSideways ? area.scrollWidth - area.clientWidth : area.scrollHeight - area.clientHeight;
    // A row that comes to rest at a card would take each step back.
    area.style.scrollSnapType = 'none';
    const fetched = window.fetch;
    const asked = [];
    window.fetch = (...args) => { asked.push(String(args[0])); return fetched(...args); };
    const times = [];
    let first, last;
    const step = (now) => {
      if (last !== undefined) times.push(now - last);
      first ??= now;
      last = now;
      if (now - first >= seconds * 1000) {
        window.fetch = fetched;
        return done({ times, asked });
      }
      const way = ((now - first) / 1000 * speed) % (2 * end);
      area[name] = way > end ? 2 * end - way : way;
      requestAnimationFrame(step);
    };
    requestAnimationFrame(step);`,
    isSideways,
    PIXELS_PER_SECOND,
    SCROLL_S,
  );
  const inTime = (times.filter((ms) => ms < 20).length / times.length) * 100;
  return { inTime, longest: Math.max(...times), asked };
}

const MAIN = "return document.querySelector('main')";
const LONG_LIST = `return document.querySelectorAll('main [aria-setsize="1840"]').length > 0`;
const LONGEST_ROW = `return [...document.querySelectorAll('main *')]
  .reduce((one, other) => (other.scrollWidth - other.clientWidth > one.scrollWidth - one.clientWidth ? other : one))`;

const named = (name) =>
  fs.readdirSync('/proc').filter((id) => {
    try {
      return fs.readFileSync(`/proc/${id}/comm`, 'utf8').startsWith(name);
    } catch {
      return false;
    }
  });
/** The app and its two web processes, which are the only ones of their name in here. */
const PARTS = {
  app: () => running(program),
  page: () => named('WebKitWebProces'),
  network: () => named('WebKitNetworkPr'),
};
const ofApp = () => Object.values(PARTS).flatMap((find) => find());
const sum = (numbers) => numbers.reduce((one, other) => one + other, 0);

/** In MiB, for each part. What several processes share is counted once. */
const memory = () =>
  Object.fromEntries(
    Object.entries(PARTS).map(([part, find]) => [
      part,
      sum(find().map((id) => Number(/^Pss:\s+(\d+)/m.exec(fs.readFileSync(`/proc/${id}/smaps_rollup`, 'utf8'))[1]))) /
        1024,
    ]),
  );
const total = (parts) => sum(Object.values(parts));

/** Time on the processor so far, in hundredths of a second. */
const worked = () =>
  sum(
    ofApp().map((id) => {
      const [user, system] = fs
        .readFileSync(`/proc/${id}/stat`, 'utf8')
        .replace(/^.*\) /, '')
        .split(' ')
        .slice(11, 13);
      return Number(user) + Number(system);
    }),
  );

/** Plays the one video that is there inside the window, until it has gone on for a while. */
async function play(app, shows) {
  const { title } = shows.find((show) => show.anilist_id === PLAYED);
  const request = {
    ...{ show: { anilist: PLAYED }, title, episode: '1', mode: 'sub', start: 'beginning' },
    ...{ backend: 'embedded', queue: [] },
  };
  await app.invoke('player_play', { request });
  await app.go('/watch');
  await until('the video', async () => {
    const now = await app.invoke('player_state');
    if (now?.error) throw new Error(`the video does not play: ${JSON.stringify(now.error)}`);
    return now?.state === 'playing' && now.position > SETTLE_S;
  });
}

async function measure(folder, starts) {
  const shows = largeShows();
  const anilist = await serveAnilist(shows);
  const data = path.join(folder, 'data');
  const log = () =>
    fs
      .readdirSync(data, { recursive: true })
      .filter((name) => name.includes('.log.'))
      .map((name) => fs.readFileSync(path.join(data, name), 'utf8'))
      .join('');
  const open = () => openApp(program, { MOONREEL_E2E_DATA_DIR: data, MOONREEL_E2E_ANILIST: anilist.address }, folder);
  /** Starts the app, and waits until Home is there and AniList is not asked any more. */
  const start = async () => {
    const before = anilist.asked;
    anilist.wait();
    const app = await open();
    anilist.answer();
    const times = await homeTimes(app, log);
    for (let seen; seen !== anilist.asked; await pause(1_000)) seen = anilist.asked;
    return { app, times, requests: anilist.asked - before };
  };

  // The app makes its own database.
  await (await open()).close();
  fill(data, folder, shows);
  // This start puts AniList's lists and the smaller pictures into the cache.
  const cold = await start();
  await cold.app.close();

  const warm = [await start()];
  while (warm.length < starts) {
    await warm.at(-1).app.close();
    warm.push(await start());
  }
  const { app } = warm.at(-1);
  try {
    await pause(SETTLE_S * 1000);
    const moments = { 'Home open': memory() };
    const before = worked();
    await pause(IDLE_S * 1000);
    const idle = (worked() - before) / IDLE_S;

    const scrolled = { Home: await scroll(app, MAIN), 'the longest row': await scroll(app, LONGEST_ROW, true) };
    const goTo = async (route, heading) => {
      await app.go(route);
      await until(`${heading}, whole`, () =>
        app.js(`${IS_WHOLE} return document.querySelector('h1')?.innerText === arguments[0] && isWhole()`, heading),
      );
    };
    await goTo('/library', 'My Library');
    scrolled['a grid of 2,000'] = await scroll(app, MAIN);
    moments['a grid of 2,000'] = memory();
    await goTo('/watchlist', 'My List');
    await app.click(
      'the tab "Completed"',
      `return [...document.querySelectorAll('[role=tab]')].find((one) => one.innerText.startsWith('Completed')) ?? null`,
    );
    await app.press('List');
    await until('the list', () => app.js(LONG_LIST));
    scrolled['a list of 1,840'] = await scroll(app, MAIN);

    const goHome = async () => {
      await app.go('/');
      await until('Home, whole', () => app.js(`${IS_WHOLE} return location.hash === '#/' && isWhole()`));
    };
    await goHome();
    await pause(SETTLE_S * 1000);
    moments['Home, after both'] = memory();
    for (let round = 0; round < ROUNDS; round += 1) {
      await goTo('/library', 'My Library');
      // It stays a list, which has no pictures to wait for.
      await app.go('/watchlist');
      await until('the list', () => app.js(LONG_LIST));
      const show = shows[round];
      await goTo(`/show/${show.anilist_id}`, show.title);
      await goHome();
    }
    await pause(SETTLE_S * 1000);
    moments[`Home, after ${ROUNDS} rounds`] = memory();

    await play(app, shows);
    moments['a video plays'] = memory();
    await app.invoke('player_command', { command: 'stop' });
    await goHome();
    await pause(SETTLE_S * 1000);
    moments['Home, after the video'] = memory();

    const of = (name) => warm.map(({ times }) => times[name]);
    const frames = Object.entries(scrolled).flatMap(([name, { inTime, longest }]) => [
      { what: `Scrolling ${name}: frames under 20 ms`, budget: 95, found: inTime, unit: '%', atLeast: true },
      { what: `Scrolling ${name}: longest frame`, budget: 100, found: longest, unit: 'ms' },
    ]);
    const rows = [
      { what: 'Home, first content from cache', budget: 1_000, found: median(of('content')), unit: 'ms' },
      { what: 'Home, usable', budget: 2_000, found: median(of('usable')), unit: 'ms' },
      ...frames,
      {
        what: 'Commands asked for by scrolling',
        budget: 0,
        found: sum(Object.values(scrolled).map(({ asked }) => asked.length)),
        gated: true,
      },
      { what: 'AniList requests to open Home, cold', budget: 4, found: cold.requests, gated: true },
      { what: 'The same within the cache lifetime', budget: 0, found: warm.at(-1).requests, gated: true },
      { what: 'Memory, Home open', budget: 300, found: total(moments['Home open']), unit: 'MB' },
      { what: 'Memory, a grid of 2,000', budget: 400, found: total(moments['a grid of 2,000']), unit: 'MB' },
      { what: 'Processor with nothing playing', budget: 1, found: idle, unit: '%', digits: 1 },
    ];
    return { rows, moments };
  } catch (error) {
    await app.picture('failed');
    throw error;
  }
}

function print(all) {
  const widths = all[0].map((_, at) => Math.max(...all.map((cells) => cells[at].length)));
  for (const cells of all)
    console.log(
      cells
        .map((cell, at) => cell.padEnd(widths[at]))
        .join('  ')
        .trimEnd(),
    );
}

/** Prints the tables, and says whether every gated budget is met. */
function report({ rows, moments }) {
  const written = rows.map(({ what, budget, found, unit = '', atLeast = false, digits = 0, gated = false }) => {
    // Judged as it is printed.
    const shown = Number(found.toFixed(digits));
    const isMet = atLeast ? shown >= budget : shown <= budget;
    const limit = `${atLeast ? 'at least' : 'at most'} ${budget} ${unit}`.trim();
    return {
      cells: [what, limit, `${shown} ${unit}`.trim(), isMet ? 'met' : 'OVER', gated ? 'gated' : ''],
      isMet,
      gated,
    };
  });
  print([['Measure', 'Budget', 'Here', '', ''], ...written.map(({ cells }) => cells)]);
  console.log();
  print([
    ['Memory in MB', ...Object.keys(PARTS), 'together'],
    ...Object.entries(moments).map(([moment, parts]) => [
      moment,
      ...[...Object.values(parts), total(parts)].map((one) => one.toFixed(0)),
    ]),
  ]);
  return written.every(({ isMet, gated }) => isMet || !gated);
}

const { values } = parseArgs({ options: { starts: { type: 'string', default: '5' } } });
const folder = path.join(kept, 'run');
try {
  if (!/^[1-9]\d*$/.test(values.starts)) throw new Error(`--starts takes a whole number, not "${values.starts}"`);
  // It starts itself once more, in a window system of its own.
  if (!isOffScreen()) takeProgram();
  const code = runOffScreen(folder, [process.execPath, self, '--starts', values.starts]);
  if (code !== null) process.exitCode = code;
  else if (!report(await measure(folder, Number(values.starts)))) process.exitCode = 1;
} catch (error) {
  console.error(`perf: ${error.message}`);
  process.exitCode = 1;
}
// The server would keep it alive.
process.exit();
