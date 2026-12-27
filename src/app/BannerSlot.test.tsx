// SPDX-License-Identifier: GPL-3.0-or-later
// Which banner is there, and what it does (docs/02, App shell).
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import type { ProjectMessage } from '../api/bindings/ProjectMessage';
import { commands } from '../api/commands';
import { installMocks, type Answers } from '../api/mocks';
import { enginePacksFixture, type EngineScene } from '../api/mocks/engine';
import { scenario, type ScenarioName } from '../api/mocks/scenarios';
import { useBannerStore } from '../features/engine/store';
import { useUntested } from '../features/engine/untested';
import { openApp } from '../test/app';
import { expectAccessible } from '../test/axe';
import { errorText } from './errorText';

afterEach(() => {
  vi.useRealTimers();
  clearMocks();
  useBannerStore.setState(useBannerStore.getInitialState());
  useUntested.setState(useUntested.getInitialState());
});

const CHANGED = 'The source may have changed: playing fails for several shows.';
const DOWN = 'The source is down for everyone. Wait for it: a new installation does not help.';
const NEWS = 'The next version of Moonreel needs a newer system.';
const message = (id: string, more: Partial<ProjectMessage> = {}): ProjectMessage => ({
  id,
  level: 'info',
  text: { en: `Message ${id}` },
  until: null,
  ...more,
});

async function open(names: ScenarioName[], more: { scene?: EngineScene; answers?: Answers; path?: string } = {}) {
  const { answers, player, pictures, engine } = scenario(names);
  installMocks({ ...answers, ...more.answers }, player, pictures, { ...engine, ...more.scene });
  const router = openApp(more.path ?? '/history');
  await screen.findByRole('heading', { level: 1 });
  return { router, user: userEvent.setup() };
}

it('shows one banner: what the project warns of, then the engine, then its news', async () => {
  const { user } = await open(['notice-warning', 'banner']);
  await screen.findByText(DOWN);
  expect(screen.queryByText(CHANGED)).toBeNull();
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'Dismiss' }));
  await screen.findByText(CHANGED);
  await act(() => emit('moonreel://updates/messages', [message('news')]));
  expect(screen.queryByText('Message news')).toBeNull();

  await user.click(screen.getByRole('button', { name: 'Dismiss' }));
  await screen.findByText('Message news');
});

it.each<[ScenarioName[], RegExp, string]>([
  [['banner'], /playing fails for several shows/, 'Check for engine update'],
  [['banner', 'engine-check-fails'], /check for an engine update did not work/, 'Check again'],
  [['banner', 'engine-update'], /newer checked engine is ready/, 'Update engine'],
  [['banner', 'engine-pinned'], /keeps the version you pinned/, 'Unpin and update'],
  [['banner', 'engine-needs-app'], /needs a newer Moonreel/, 'Open engine page'],
  [['banner', 'engine-untested'], /^The untested engine has problems/, 'Use the checked engine'],
  [['banner-nothing'], /there is no checked update yet/, 'Try newest ani-cli (untested)'],
  [['banner-nothing', 'engine-untested-failed'], /did not work either/, 'Open engine page'],
  [['banner', 'engine-no-keys'], /there is no checked update yet/, 'Try newest ani-cli (untested)'],
])('offers what helps at %j', async (names, text, label) => {
  await open(names);

  await screen.findByText(text);
  screen.getByRole('button', { name: label });
});

it.each<[ScenarioName[], string]>([
  [['banner', 'engine-update'], 'Update engine'],
  [['banner', 'engine-pinned'], 'Unpin and update'],
  [['banner', 'engine-untested'], 'Use the checked engine'],
])('does it at %j', async (names, label) => {
  const { user } = await open(names);

  await user.click(await screen.findByRole('button', { name: label }));

  await waitFor(() => expect(screen.queryByRole('button', { name: label })).toBeNull());
});

it('unpins and updates in one press, also with automatic updates off', async () => {
  const { user } = await open(['banner', 'engine-pinned']);
  await commands.settings_set('engine.auto_update', false);

  await user.click(await screen.findByRole('button', { name: 'Unpin and update' }));

  await waitFor(() => expect(screen.queryByText(/The source may have changed/)).toBeNull());
  const { packs } = await commands.engine_packs();
  expect(packs.find((pack) => pack.active)).toMatchObject({ id: '0.0.1-fixture-1', pinned: false });
});

it('says why the update was not installed', async () => {
  const { user } = await open(['banner', 'engine-pinned'], {
    answers: { engine_install_pack: () => Promise.reject({ code: 'updates.pack_install_failed', retryable: true }) },
  });

  await user.click(await screen.findByRole('button', { name: 'Unpin and update' }));

  expect(await screen.findAllByText(errorText({ code: 'updates.pack_install_failed' }).title)).not.toHaveLength(0);
  screen.getByRole('button', { name: 'Unpin and update' });
});

it('tells after a check without a find to try the newest ani-cli, and leads there', async () => {
  const { user } = await open(['banner']);

  await user.click(await screen.findByRole('button', { name: 'Check for engine update' }));
  await user.click(await screen.findByRole('button', { name: 'Try newest ani-cli (untested)' }));

  await screen.findByRole('dialog', { name: 'Try the newest ani-cli?' });
});

it('gives the focus to the heading when the newest ani-cli has ended the banner', async () => {
  const { user } = await open(['banner-nothing']);
  await user.click(await screen.findByRole('button', { name: 'Try newest ani-cli (untested)' }));
  await user.click(await screen.findByRole('button', { name: 'Download and check' }));
  await user.click(await screen.findByRole('button', { name: 'Use this version' }));

  await user.click(await screen.findByRole('button', { name: 'Done' }));

  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1 })));
});

it('gives the focus back to the banner that is still there', async () => {
  const { user } = await open(['banner-nothing']);
  const opener = await screen.findByRole('button', { name: 'Try newest ani-cli (untested)' });
  await user.click(opener);

  await user.click(await screen.findByRole('button', { name: 'Cancel' }));

  await waitFor(() => expect(document.activeElement).toBe(opener));
});

it('leads to the engine page, and there has no link to it', async () => {
  const { router, user } = await open(['banner', 'engine-needs-app']);

  await user.click(await screen.findByRole('button', { name: 'Open engine page' }));

  await waitFor(() => expect(router.state.location.pathname).toBe('/settings/engine'));
  screen.getByText(/needs a newer Moonreel/);
  expect(screen.queryByRole('button', { name: 'Open engine page' })).toBeNull();
});

it('comes back once there is an update for a pinned version too', async () => {
  let packs = scenario(['banner']).engine.packs;
  const { user } = await open(['banner'], {
    answers: { engine_packs: () => ({ ...enginePacksFixture, ...packs }) },
  });
  await screen.findByText(CHANGED);
  await user.click(screen.getByRole('button', { name: 'Dismiss' }));

  const available = scenario(['engine-update']).engine.packs?.available;
  packs = { ...scenario(['engine-pinned']).engine.packs, available };
  await act(() => emit('moonreel://engine/packs', null));

  await screen.findByRole('button', { name: 'Unpin and update' });
});

it('comes back once there is an update, and when the engine breaks another time', async () => {
  let packs = scenario(['banner']).engine.packs;
  const { user } = await open(['banner'], {
    answers: { engine_packs: () => ({ ...enginePacksFixture, ...packs }) },
  });
  await screen.findByText(CHANGED);
  await user.click(screen.getByRole('button', { name: 'Dismiss' }));
  expect(screen.queryByText(CHANGED)).toBeNull();

  packs = scenario(['engine-update']).engine.packs;
  await act(() => emit('moonreel://engine/packs', null));
  await screen.findByText(/newer checked engine is ready/);
  await user.click(screen.getByRole('button', { name: 'Dismiss' }));

  await act(() => emit('moonreel://engine/health-banner', null));
  await act(() => emit('moonreel://engine/health-banner', { level: 'warning', code: 'engine.source_changed' }));
  await screen.findByText(/newer checked engine is ready/);
});

it('writes a message as text, in the language it has', async () => {
  await open([], { scene: { messages: [message('a', { text: { en: '<b>Wait</b> for it' } })] } });

  expect((await screen.findByText('<b>Wait</b> for it')).lang).toBe('en');
});

it('leaves out a message that is over, and one that was put away', async () => {
  const { user } = await open([], {
    scene: { messages: [message('over', { until: 1 }), message('first'), message('second')] },
  });

  await screen.findByText('Message first');
  await user.click(screen.getByRole('button', { name: 'Dismiss' }));
  await screen.findByText('Message second');
  expect(screen.queryByText('Message over')).toBeNull();
});

it('takes a message away when its time is over', async () => {
  const length = 60 * 60 * 1000;
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const until = Math.floor((Date.now() + length) / 1000);
  await open([], { scene: { messages: [message('short', { until })] } });
  await screen.findByText('Message short');

  act(() => {
    vi.advanceTimersByTime(length - 60_000);
  });
  screen.getByText('Message short');
  act(() => {
    vi.advanceTimersByTime(60_000);
  });

  expect(screen.queryByText('Message short')).toBeNull();
});

it('takes it away soon after a sleep that its timer did not count', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const until = Math.floor(Date.now() / 1000) + 60 * 24 * 60 * 60;
  await open([], { scene: { messages: [message('short', { until })] } });
  await screen.findByText('Message short');

  vi.setSystemTime(until * 1000 + 1);
  screen.getByText('Message short');
  act(() => {
    vi.advanceTimersByTime(60_000);
  });

  expect(screen.queryByText('Message short')).toBeNull();
});

it('shows a message of the project that was there at the start', async () => {
  await open(['notice']);

  await screen.findByText(NEWS);
});

const available = () => act(() => emit('moonreel://updates/available', { pack: '0.0.1-fixture-1', version: '0.0.1' }));

it('tells of an update that waits for the user, and leads to it', async () => {
  const { router, user } = await open([]);

  await available();
  await screen.findByText('A checked version of ani-cli, 0.0.1, can be installed.');
  await user.click(screen.getByRole('button', { name: 'Show' }));

  await waitFor(() => expect(router.state.location.pathname).toBe('/settings/engine'));
});

it('tells of it by the page alone where the page is open', async () => {
  await open([], { path: '/settings/engine' });

  await available();

  expect(screen.queryByText(/can be installed/)).toBeNull();
});
