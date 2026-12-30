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
const report = (online: boolean) => act(() => emit('moonreel://app/connection', { service: 'anilist', online }));

async function open(answers: Answers = {}) {
  installMocks(answers);
  openApp('/');
  await screen.findByRole('list', { name: 'Continue watching' });
}

it('says offline when AniList cannot be reached and clears when back online', async () => {
  await open();

  await report(false);
  expect(banner()).not.toBeNull();

  await report(true);
  expect(banner()).toBeNull();
});

it('stays put away until the connection has come back and gone again', async () => {
  const user = userEvent.setup();
  await open();
  await report(false);
  await user.click(screen.getByRole('button', { name: 'Dismiss' }));

  await report(false);
  expect(banner()).toBeNull();

  await report(true);
  await report(false);
  expect(banner()).not.toBeNull();
});

const reached = () => {
  void emit('moonreel://app/connection', { service: 'anilist', online: true });
  return null;
};

it('asks AniList on Retry, also when all on screen is fresh', async () => {
  const check = vi.fn(reached);
  const user = userEvent.setup();
  await open({ catalog_check_connection: check });
  await report(false);

  await user.click(screen.getByRole('button', { name: 'Retry' }));

  await waitFor(() => expect(banner()).toBeNull());
  expect(check).toHaveBeenCalledTimes(1);
});

it('gives the heading the focus that goes with the banner', async () => {
  const check = () => {
    void emit('moonreel://app/connection', { service: 'anilist', online: true });
    return null;
  };
  const user = userEvent.setup();
  await open({ catalog_check_connection: check });
  await report(false);

  screen.getByRole('button', { name: 'Retry' }).focus();
  await user.keyboard('{Enter}');

  await waitFor(() => expect(banner()).toBeNull());
  expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1 }));
});
