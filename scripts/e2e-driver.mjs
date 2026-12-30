// SPDX-License-Identifier: GPL-3.0-or-later
// Drives a built `e2e` app on Linux as a user would (docs/15-testing.md, End-to-end): off the
// screen, with folders of its own and no network but 127.0.0.0/8. `WebKitWebDriver` is asked with
// `fetch`, so no package is needed. It needs that program, KWin, `dbus-run-session` and `unshare`.
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const PORT = 4455;
const LONGEST_WAIT_MS = 20_000;
/** Longer than the 30 s that WebDriver gives a script. */
const LONGEST_ANSWER_MS = 40_000;
/** A start takes about half a second. */
const LONGEST_START_MS = 10_000;
const INSIDE = 'MOONREEL_E2E_OFF_SCREEN';

const pause = () => new Promise((resolve) => setTimeout(resolve, 100));

/** The key codes of WebDriver for keys that write nothing. */
export const KEY = {
  tab: '\uE004',
  enter: '\uE007',
  shift: '\uE008',
  control: '\uE009',
  alt: '\uE00A',
  space: '\uE00D',
  end: '\uE010',
  left: '\uE012',
  right: '\uE014',
  escape: '\uE00C',
  down: '\uE015',
};

/** In the page: what an element is called, about as the accessibility tree has it. */
export const NAME_OF = `const nameOf = (one) => (
  one.ariaLabel
  || (one.getAttribute('aria-labelledby') ?? '').split(' ').map((id) => document.getElementById(id)?.innerText ?? '').join(' ').trim()
  || one.innerText
  || [...(one.labels ?? [])].map((label) => label.innerText).join(' ')
).trim();`;

/** Whether this is the second time of `runOffScreen`. */
export const isOffScreen = () => Boolean(process.env[INSIDE]);

/** Asks until there is an answer. */
export async function until(what, ask) {
  for (const end = Date.now() + LONGEST_WAIT_MS; Date.now() < end; await pause()) {
    const answer = await ask();
    if (answer) return answer;
  }
  throw new Error(`waited too long: ${what}`);
}

/**
 * Starts this script once more, in a window system of its own, and answers with its exit code.
 * Null when this is that second time. `folder` becomes the home of all it starts, and is emptied first.
 */
export function runOffScreen(folder, argv = process.argv) {
  if (isOffScreen()) return null;
  // Only one of its own is emptied.
  const mark = path.join(folder, '.moonreel-e2e');
  if (fs.existsSync(folder) && fs.readdirSync(folder).length > 0 && !fs.existsSync(mark)) {
    throw new Error(`${folder} holds files that this script did not put there`);
  }
  fs.rmSync(folder, { recursive: true, force: true });
  fs.mkdirSync(folder, { recursive: true });
  fs.writeFileSync(mark, '');
  // Sockets have to have short names, and no other session may share them.
  const runtime = fs.mkdtempSync(path.join(process.env.XDG_RUNTIME_DIR ?? '/tmp', 'mr-'));
  const at = (name) => {
    fs.mkdirSync(path.join(folder, name), { recursive: true });
    return path.join(folder, name);
  };
  const env = {
    [INSIDE]: '1',
    PATH: `${path.dirname(process.execPath)}:/usr/bin:/bin`,
    LANG: 'C.UTF-8',
    HOME: at('home'),
    XDG_DATA_HOME: at('home/data'),
    XDG_CONFIG_HOME: at('home/config'),
    XDG_CACHE_HOME: at('home/cache'),
    XDG_STATE_HOME: at('home/state'),
    XDG_RUNTIME_DIR: runtime,
    TMPDIR: at('tmp'),
    GDK_BACKEND: 'wayland',
  };
  // KWin ends with the command it is given, and takes one without arguments.
  const start = path.join(folder, 'start.sh');
  const code = path.join(folder, 'exit-code');
  const quoted = argv.map((one) => `'${one.replaceAll("'", `'\\''`)}'`).join(' ');
  fs.writeFileSync(start, `#!/bin/sh\n${quoted} >'${folder}/output' 2>&1\necho $? >'${code}'\n`, { mode: 0o755 });
  const messages = fs.openSync(path.join(folder, 'session.log'), 'w');
  spawnSync(
    'unshare',
    [
      // With processes of its own, so that nothing is left when this one ends.
      ...['--user', '--map-current-user', '--keep-caps', '--net'],
      ...['--pid', '--fork', '--kill-child', '--mount-proc', '--'],
      ...['sh', '-c', 'ip link set lo up && exec "$@"', 'sh'],
      ...['dbus-run-session', '--', 'kwin_wayland', '--virtual', '--width', '1280', '--height', '900'],
      ...['--no-lockscreen', '--exit-with-session', start],
    ],
    { env, stdio: ['ignore', messages, messages] },
  );
  fs.rmSync(runtime, { recursive: true, force: true });
  if (!fs.existsSync(code)) throw new Error(`the window system did not start, see ${folder}/session.log`);
  process.stdout.write(fs.readFileSync(path.join(folder, 'output')));
  return Number(fs.readFileSync(code, 'utf8'));
}

/** The processes that run this file, also when another one has taken its place since. */
export const running = (file) =>
  fs
    .readdirSync('/proc')
    .filter((name) => /^\d+$/.test(name))
    .map(Number)
    .filter((id) => {
      try {
        return fs.readlinkSync(`/proc/${id}/exe`).replace(/ \(deleted\)$/, '') === file;
      } catch {
        return false;
      }
    });

async function ask(method, place, body, wait = LONGEST_ANSWER_MS) {
  const response = await fetch(`http://127.0.0.1:${PORT}${place}`, {
    method,
    headers: { 'content-type': 'application/json' },
    body: body && JSON.stringify(body),
    signal: AbortSignal.timeout(wait),
  });
  const { value } = await response.json();
  if (value?.error) throw new Error(`${value.error}: ${value.message}`);
  return value;
}

/** The driver with the program under it. Null when the program was not listening. */
async function startDriver(program, env) {
  const driver = spawn('WebKitWebDriver', [`--port=${PORT}`], {
    env: { ...process.env, ...env, TAURI_AUTOMATION: 'true', TAURI_WEBVIEW_AUTOMATION: 'true' },
    stdio: 'ignore',
  });
  const ended = new Promise((resolve) => driver.once('exit', resolve));
  const stop = async () => {
    driver.kill();
    await ended;
  };
  await until('the driver', () => ask('GET', '/status').catch(() => false));
  const capabilities = { alwaysMatch: { 'webkitgtk:browserOptions': { binary: program, args: [] } } };
  try {
    const { sessionId } = await ask('POST', '/session', { capabilities }, LONGEST_START_MS);
    return { sessionId, stop };
  } catch (error) {
    await stop();
    if (error.name !== 'TimeoutError') throw error;
    for (const id of running(program)) process.kill(id);
    await until('the end of the app', () => running(program).length === 0);
    return null;
  }
}

/** Starts the program under the driver. `folder` gets the pictures. */
export async function openApp(program, env, folder) {
  // wry 0.58 lets the driver in before it listens for it (`register_automation` comes last in the
  // making of a web view). A driver that is quicker is never answered, about once in fifteen starts,
  // and only a new start helps.
  let started = null;
  for (let left = 3; left > 0 && !started; left -= 1) started = await startDriver(program, env);
  if (!started) throw new Error('the app never listened to the driver');
  const { sessionId, stop } = started;
  const session = `/session/${sessionId}`;

  const js = (script, ...args) => ask('POST', `${session}/execute/sync`, { script, args });
  const later = (script, ...args) => ask('POST', `${session}/execute/async`, { script, args });
  /**
   * Clicks what `script` returns, and waits for it to be there. A click only says that it was
   * sent: the flow has to see on the page what it did. With `ends` the app may be gone before the
   * driver has heard of the click.
   */
  const click = (what, script, args = [], { ends = false } = {}) =>
    until(what, async () => {
      const found = await js(script, ...args);
      if (!found) return false;
      // Refused while something is still moving or in front of it.
      return ask('POST', `${session}/element/${Object.values(found)[0]}/click`, {}).then(
        () => true,
        (error) => {
          if (ends && error.message.includes('Session terminated')) return true;
          if (/^element (not interactable|click intercepted)|^stale element/.test(error.message)) return false;
          throw error;
        },
      );
    });

  /** Rests the pointer on what `script` returns. */
  const hover = (what, script, ...args) =>
    until(what, async () => {
      const found = await js(script, ...args);
      if (!found) return false;
      // Twice: the first one only says where the pointer is.
      const actions = [5, 0].map((x) => ({ type: 'pointerMove', duration: 0, x, y: 0, origin: found }));
      await ask('POST', `${session}/actions`, { actions: [{ type: 'pointer', id: 'mouse', actions }] });
      return true;
    });

  const sendKeys = (actions) =>
    ask('POST', `${session}/actions`, { actions: [{ type: 'key', id: 'keyboard', actions }] });
  const down = (value) => ({ type: 'keyDown', value });
  const up = (value) => ({ type: 'keyUp', value });
  /** Presses one key after the other, on what has the focus. */
  const write = (...texts) =>
    sendKeys(
      texts
        .join('')
        .split('')
        .flatMap((key) => [down(key), up(key)]),
    );

  const app = {
    js,
    click,
    hover,
    /** Runs a script that takes its time: it is given `done`, which it calls with its answer. */
    later,
    /** A command of the host, for what a flow only needs to have been done. */
    invoke: async (command, args = {}) => {
      const [value, error] = await later(
        `const [command, args, done] = arguments;
          window.__TAURI_INTERNALS__.invoke(command, args).then((value) => done([value, null]), (error) => done([null, error]));`,
        command,
        args,
      );
      if (error) throw new Error(`${command}: ${JSON.stringify(error)}`);
      return value;
    },
    go: (route) => js('location.hash = arguments[0]', route),
    sees: (text) => until(`"${text}"`, () => js('return document.body.innerText.includes(arguments[0])', text)),
    /** Presses the last control of this name, which is the one of the dialog on top. */
    press: (name, options) =>
      click(
        `a control "${name}"`,
        `${NAME_OF} return [...document.querySelectorAll('button, a, [role=checkbox], [role=radio], [role=tab], [role=menuitem]')]
          .filter((one) => nameOf(one) === arguments[0] && !one.matches(':disabled, [data-disabled]')).pop() ?? null`,
        [name],
        options,
      ),
    write,
    /** Writes `text` in the place of what the field that `selector` finds holds, then the keys after it. */
    type: (selector, text, ...after) =>
      until(`a field ${selector}`, async () => {
        const isThere = await js(
          'const field = document.querySelector(arguments[0]); field?.focus(); field?.select(); return document.activeElement === field && field !== null',
          selector,
        );
        if (!isThere) return false;
        await write(text, ...after);
        return true;
      }),
    /** Presses these keys together, on what has the focus. */
    keys: (...keys) => sendKeys([...keys.map(down), ...keys.toReversed().map(up)]),
    /** The name of what has the focus, and an empty string for the page itself. */
    focused: () => js(`${NAME_OF} const one = document.activeElement; return one === document.body ? '' : nameOf(one)`),
    picture: async (name) =>
      fs.writeFileSync(path.join(folder, `${name}.png`), await ask('GET', `${session}/screenshot`), 'base64'),
    reload: () => ask('POST', `${session}/refresh`, {}),
    /** Ends the app, unless it has ended itself, and the driver. */
    close: async () => {
      await ask('DELETE', session).catch(() => undefined);
      await stop();
    },
  };
  await until('the page', () => js("return document.querySelector('h1') !== null"));
  // A click is aimed by coordinates, which the driver divides by the scale of the text.
  const scale = await js('return window.devicePixelRatio');
  if (scale !== 1) throw new Error(`clicks are only exact at scale 1, and this one is ${scale}`);
  return app;
}
