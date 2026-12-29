// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import changelog from 'virtual:changelog';
import { installMocks, type Answers } from '../../api/mocks';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { settingsFixture } from '../../api/mocks/settings';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(clearMocks);

async function open(answers: Answers = {}, names: ScenarioName[] = []) {
  const { storage, update } = scenario(names);
  installMocks(answers, undefined, undefined, undefined, undefined, storage, update);
  openApp('/settings/about');
  await screen.findByRole('heading', { level: 2, name: 'Moonreel' });
  return userEvent.setup();
}

const part = (name: string) => within(screen.getByRole('region', { name }));

it('shows Moonreel identity, version, licence, disclaimer, and no third-party licences section', async () => {
  await open();

  screen.getByText('Version 0.0.0-mock');
  screen.getByText('AppImage');
  screen.getByText('Free software under the GPL-3.0-or-later');
  part('Disclaimer').getByText(/^Moonreel is a local-first desktop anime library/);
  await screen.findByRole('button', { name: 'Read the licence' });
  expect(screen.queryByRole('region', { name: 'Third-party licences' })).toBeNull();
  expect(screen.queryByRole('region', { name: 'Updates' })).toBeNull();
  await expectAccessible();
});

it('shows what changed when asked', async () => {
  const user = await open();
  expect(screen.queryByText(changelog[0]!.intro[0]!)).toBeNull();

  await user.click(screen.getByRole('button', { name: "What's new" }));

  const dialog = within(await screen.findByRole('dialog', { name: "What's new" }));
  dialog.getByText(changelog[0]!.intro[0]!);
});

it('leads to the tag of a version that was published', async () => {
  const external = vi.fn(() => null);
  const user = await open({
    app_bootstrap: () => ({
      version: '0.0.0-mock',
      install_kind: 'appimage',
      repository: 'https://github.com/paukot/Moonreel',
      published: true,
      settings: settingsFixture,
      setup: { completed: true, notice_accepted: true, anicli_import_offered: true },
    }),
    app_open_external: external,
  });

  await user.click(screen.getByRole('button', { name: 'Source for this version' }));

  await waitFor(() =>
    expect(external).toHaveBeenCalledWith({ url: 'https://github.com/paukot/Moonreel/tree/v0.0.0-mock' }),
  );
});

it.each([
  ['Source code', 'https://github.com/paukot/Moonreel'],
  ['Report a problem', 'https://github.com/paukot/Moonreel/issues/new/choose'],
  [
    'Rules of the issue tracker',
    'https://github.com/paukot/Moonreel/blob/main/docs/13-legal-and-distribution.md#the-projects-public-face',
  ],
])('opens "%s" in the browser', async (name, address) => {
  const external = vi.fn(() => null);
  const user = await open({ app_open_external: external });

  await user.click(screen.getByRole('button', { name }));

  await waitFor(() => expect(external).toHaveBeenCalledWith({ url: address }));
});

it('tells when the browser could not be opened', async () => {
  const user = await open({
    app_open_external: () => Promise.reject({ code: 'app.internal', retryable: false }),
  });

  await user.click(screen.getByRole('button', { name: 'Report a problem' }));

  await screen.findAllByText('Something went wrong inside Moonreel.');
});

it("shows Moonreel's licence", async () => {
  const user = await open();

  await user.click(await screen.findByRole('button', { name: 'Read the licence' }));

  const dialog = await screen.findByRole('dialog', { name: 'Licence of Moonreel' });
  expect(dialog.textContent).toContain('GNU GENERAL PUBLIC LICENSE');
});
