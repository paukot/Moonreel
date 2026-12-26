// SPDX-License-Identifier: GPL-3.0-or-later
// The "You are offline" banner (docs/02, Shared states).
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../api/mocks';
import { openApp } from '../test/app';

afterEach(() => clearMocks());

const banner = () => screen.queryByText('You are offline');
const report = (service: 'source' | 'anilist', online: boolean) =>
  act(() => emit('moonreel://app/connection', { service, online }));

async function open(answers: Answers = {}) {
  installMocks(answers);
  openApp('/');
  await screen.findByRole('list', { name: 'Trending now' });
}

it('says offline only while nothing that was asked is reached', async () => {
  await open();

  await report('source', true);
  await report('anilist', false);
  expect(banner()).toBeNull();

  await report('source', false);
  expect(banner()).not.toBeNull();

  await report('anilist', true);
  expect(banner()).toBeNull();
});

it('stays put away until the connection has come back and gone again', async () => {
  const user = userEvent.setup();
  await open();
  await report('anilist', false);
  await user.click(screen.getByRole('button', { name: 'Dismiss' }));

  await report('anilist', false);
  await report('source', false);
  expect(banner()).toBeNull();

  await report('source', true);
  await report('source', false);
  expect(banner()).not.toBeNull();
});

it('asks AniList on Retry, also when all on screen is fresh, and leaves the source alone', async () => {
  const check = vi.fn(() => {
    void emit('moonreel://app/connection', { service: 'anilist', online: true });
    return null;
  });
  const search = vi.fn(() => []);
  const user = userEvent.setup();
  await open({ catalog_check_connection: check, engine_search: search });
  await report('anilist', false);

  await user.click(screen.getByRole('button', { name: 'Retry' }));

  await waitFor(() => expect(banner()).toBeNull());
  expect(check).toHaveBeenCalledTimes(1);
  expect(search).not.toHaveBeenCalled();
});

it('gives the heading the focus that goes with the banner', async () => {
  const check = () => {
    void emit('moonreel://app/connection', { service: 'anilist', online: true });
    return null;
  };
  const user = userEvent.setup();
  await open({ catalog_check_connection: check });
  await report('anilist', false);

  screen.getByRole('button', { name: 'Retry' }).focus();
  await user.keyboard('{Enter}');

  await waitFor(() => expect(banner()).toBeNull());
  expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1 }));
});
