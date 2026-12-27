// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { appOfferFixture } from '../../api/mocks/updates';
import changelog from 'virtual:changelog';
import { commands } from '../../api/commands';
import { installMocks, type Answers } from '../../api/mocks';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { licencesFixture, settingsFixture } from '../../api/mocks/settings';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { pressAndFail, unreadable } from '../../test/retry';

afterEach(clearMocks);

async function open(answers: Answers = {}, names: ScenarioName[] = []) {
  const { storage, update } = scenario(names);
  installMocks(answers, undefined, undefined, undefined, undefined, storage, update);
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

const updates = () => part('Updates');

it('says when it last looked for a new version, and looks again', async () => {
  const user = await open({}, ['update-never']);
  updates().getByText('Not checked yet');
  expect(updates().queryByText('Moonreel is up to date.')).toBeNull();

  await user.click(updates().getByRole('button', { name: 'Check now' }));

  await updates().findByText('Moonreel is up to date.');
  updates().getByText('Last checked 1 minute ago');
});

it('says only when it last looked before a list has answered in this run', async () => {
  await open({}, ['update-not-yet']);
  updates().getByText('Last checked 3 hours ago');
  expect(updates().queryByText('Moonreel is up to date.')).toBeNull();
});

it('offers only the restart once a version is installed', async () => {
  await open({}, ['update-installed']);
  updates().getByText('Moonreel 0.2.0 is installed and runs from the next start on.');
  updates().getByRole('button', { name: 'Restart now' });
  for (const name of ['Check now', 'Install and restart', 'Skip this version']) {
    expect(updates().queryByRole('button', { name })).toBeNull();
  }
});

it('says so when it could not look', async () => {
  const user = await open({}, ['update-check-fails']);

  await user.click(updates().getByRole('button', { name: 'Check now' }));

  await screen.findAllByText('Could not check for app updates.');
});

it('offers a new version, also one that was skipped', async () => {
  const user = await open({}, ['update']);
  updates().getByText('Moonreel 0.2.0 is available.');
  updates().getByRole('button', { name: "What's new in 0.2.0" });
  await expectAccessible();

  await user.click(updates().getByRole('button', { name: 'Skip this version' }));

  await updates().findByText('You skipped this version.');
  expect(updates().queryByRole('button', { name: 'Skip this version' })).toBeNull();
  await user.click(updates().getByRole('button', { name: 'Install and restart' }));
  await updates().findByRole('progressbar');
  // What was pressed is gone, and the focus is on what took its place.
  await waitFor(() => expect(document.activeElement).toBe(updates().getByRole('button', { name: 'Cancel' })));
});

it('says why a version was not installed, with both ways on', async () => {
  await open({}, ['update-failed']);

  updates().getByText(/was not installed\. The downloaded file is not one the project has signed/);
  updates().getByRole('button', { name: 'Install and restart' });
  updates().getByRole('button', { name: 'Open download page' });
});

it('ends the question when the installation fails before its download', async () => {
  const user = await open(
    {
      updates_install_app: ({ confirmed }) => {
        if (!confirmed) {
          return Promise.reject({
            code: 'updates.app_busy',
            params: { downloads: 1, playing: 0 },
            retryable: false,
          });
        }
        void emit('moonreel://updates/app', {
          state: {
            kind: 'failed',
            error: { code: 'updates.app_install_failed', params: { reason: 'disk' }, retryable: true },
          },
          offer: appOfferFixture,
          answered: true,
        });
        return null;
      },
    },
    ['update'],
  );
  await user.click(updates().getByRole('button', { name: 'Install and restart' }));
  const dialog = within(await screen.findByRole('dialog', { name: 'Install Moonreel 0.2.0 now?' }));

  await user.click(dialog.getByRole('button', { name: 'Install and restart' }));

  await screen.findByText(/was not installed\. The new version could not be saved/);
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
});

it('offers the version again when the user looks after a failure', async () => {
  const user = await open({}, ['update-failed']);

  await user.click(updates().getByRole('button', { name: 'Check now' }));

  await updates().findByText('Moonreel 0.2.0 is available.');
});

it('knows nothing of another channel before that has answered', async () => {
  const user = await open({}, ['update']);
  await user.click(updates().getByRole('combobox', { name: 'Versions to look for' }));
  await user.click(await screen.findByRole('option', { name: 'Releases' }));

  await updates().findByText('Not checked yet');
  expect(updates().queryByText('Moonreel 0.2.0 is available.')).toBeNull();
});

it('says how a copy of the system is updated', async () => {
  const { update } = scenario(['update-announce']);
  await open({
    app_bootstrap: () => ({
      version: '0.0.0-mock',
      install_kind: 'system',
      repository: 'https://github.com/paukot/Moonreel',
      published: true,
      settings: settingsFixture,
      app_update: { state: { kind: 'idle' }, answered: true, ...update.known },
      setup: { completed: true, notice_accepted: true, anicli_import_offered: true },
    }),
  });

  updates().getByText('Update it the way you installed it.');
  updates().getByRole('button', { name: 'Open download page' });
  expect(updates().queryByRole('button', { name: 'Install and restart' })).toBeNull();
});

it('writes which versions to look for', async () => {
  const user = await open();
  await user.click(updates().getByRole('switch', { name: 'Check for new versions automatically' }));
  await user.click(updates().getByRole('combobox', { name: 'Versions to look for' }));
  await user.click(await screen.findByRole('option', { name: 'Releases' }));

  await waitFor(async () =>
    expect(await commands.settings_get_all()).toMatchObject({
      'updates.app_auto_check': false,
      'updates.channel': 'stable',
    }),
  );
});

it.each<[ScenarioName, string]>([
  ['update-off', 'This build does not check for new versions of Moonreel.'],
  ['database-unreadable', 'Moonreel cannot look for new versions while its data cannot be read.'],
])('has nothing to set and leads to the releases at %s', async (name, text) => {
  const external = vi.fn(() => null);
  const user = await open({ app_open_external: external }, [name]);
  updates().getByText(text);
  expect(updates().queryByRole('switch')).toBeNull();
  expect(updates().queryByRole('button', { name: 'Check now' })).toBeNull();

  await user.click(updates().getByRole('button', { name: 'Open releases' }));

  await waitFor(() => expect(external).toHaveBeenCalledWith({ url: 'https://github.com/paukot/Moonreel/releases' }));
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

it.each([
  ['the button that shows them', licencesFixture, () => screen.getByRole('button', { name: '3 components' })],
  [
    'the title of the page, where there are none to show',
    { ...licencesFixture, packages: [], texts: [] },
    () => screen.getByRole('heading', { level: 2, name: 'About' }),
  ],
])('keeps Retry and the focus while the licences cannot be read, and then goes to %s', async (_, licences, next) => {
  const read = unreadable();
  const user = await open({ app_licences: read.answer });
  const retry = await screen.findByRole('button', { name: 'Retry' });

  await pressAndFail(user, read);
  read.recover(() => licences);
  await user.click(retry);

  await waitFor(() => expect(retry.isConnected).toBe(false));
  await waitFor(() => expect(document.activeElement).toBe(next()));
});
