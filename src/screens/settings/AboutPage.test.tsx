// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import changelog from 'virtual:changelog';
import { installMocks, type Answers } from '../../api/mocks';
import { licencesFixture, settingsFixture } from '../../api/mocks/settings';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(clearMocks);

async function open(answers: Answers = {}) {
  installMocks(answers);
  openApp('/settings/about');
  await screen.findByRole('heading', { level: 2, name: 'Moonreel' });
  return userEvent.setup();
}

const part = (name: string) => within(screen.getByRole('region', { name }));

it('says what this copy is and what is in it', async () => {
  await open();

  screen.getByText('Version 0.0.0-mock');
  screen.getByText('AppImage');
  screen.getByText('Free software under the GPL-3.0-or-later');
  part('Disclaimer').getByText(/^Moonreel is a graphical front end for ani-cli\./);
  await screen.findByRole('button', { name: 'Read the licence' });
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

it('lists the third-party licences when asked, and shows the texts of each', async () => {
  const user = await open();
  const show = await screen.findByRole('button', { name: '3 components' });
  expect(show.getAttribute('aria-expanded')).toBe('false');
  expect(screen.queryByRole('list', { name: 'Third-party licences' })).toBeNull();

  await user.click(show);

  expect(show.getAttribute('aria-expanded')).toBe('true');
  const list = within(screen.getByRole('list', { name: 'Third-party licences' }));
  list.getByText('serde 1.0.229');
  await user.click(list.getByRole('button', { name: 'MIT OR Apache-2.0, licence of serde 1.0.229' }));
  const dialog = await screen.findByRole('dialog', { name: 'Licence of serde 1.0.229' });
  expect(dialog.textContent).toContain(licencesFixture.texts[1]);
  expect(dialog.textContent).toContain(licencesFixture.texts[2]);
});

it('says so where the build made no list', async () => {
  await open({ app_licences: () => ({ ...licencesFixture, packages: [], texts: [] }) });

  await screen.findByText('The list is made when the app is built. This copy has none.');
});

it('tells when the licences could not be read, and reads them again when asked', async () => {
  let fails = true;
  const user = await open({
    app_licences: () => (fails ? Promise.reject({ code: 'app.internal', retryable: false }) : licencesFixture),
  });
  const alert = await screen.findByRole('alert');

  fails = false;
  await user.click(within(alert).getByRole('button', { name: 'Retry' }));

  await screen.findByRole('button', { name: '3 components' });
});
