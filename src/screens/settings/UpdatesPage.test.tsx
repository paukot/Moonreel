// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import changelog from 'virtual:changelog';
import { commands } from '../../api/commands';
import { installMocks, type Answers } from '../../api/mocks';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { settingsFixture } from '../../api/mocks/settings';
import { appOfferFixture } from '../../api/mocks/updates';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(clearMocks);

async function open(answers: Answers = {}, names: ScenarioName[] = []) {
  const { storage, update } = scenario(names);
  installMocks(answers, undefined, undefined, undefined, storage, update);
  openApp('/settings/updates');
  await screen.findByRole('heading', { level: 2, name: 'Updates' });
  return userEvent.setup();
}

const page = () => within(screen.getByRole('region', { name: 'Updates' }));

it('says when it last looked for a new version, and looks again', async () => {
  const user = await open({}, ['update-never']);
  page().getByText('Version 0.0.0-mock');
  page().getByText('Not checked yet');
  expect(page().queryByText('Moonreel is up to date.')).toBeNull();

  await user.click(page().getByRole('button', { name: 'Check now' }));

  await page().findByText('Moonreel is up to date.');
  page().getByText('Last checked 1 minute ago');
  await expectAccessible();
});

it('shows what changed, also when nothing can be looked for', async () => {
  await open({}, ['update-off']);

  const changes = within(screen.getByRole('region', { name: "What's new" }));
  changes.getByText(changelog[0]!.intro[0]!);
});

it('says only when it last looked before a list has answered in this run', async () => {
  await open({}, ['update-not-yet']);
  page().getByText('Last checked 3 hours ago');
  expect(page().queryByText('Moonreel is up to date.')).toBeNull();
});

it('offers only the restart once a version is installed', async () => {
  await open({}, ['update-installed']);
  page().getByText('Moonreel 0.2.0 is installed and runs from the next start on.');
  page().getByRole('button', { name: 'Restart now' });
  for (const name of ['Check now', 'Install and restart', 'Skip this version']) {
    expect(page().queryByRole('button', { name })).toBeNull();
  }
});

it('says so when it could not look', async () => {
  const user = await open({}, ['update-check-fails']);

  await user.click(page().getByRole('button', { name: 'Check now' }));

  await screen.findAllByText('Could not check for app updates.');
});

it('offers a new version, shows sidebar badge, and notifies on arrival', async () => {
  const user = await open({}, ['update']);
  page().getByText('Moonreel 0.2.0 is available.');
  page().getByRole('button', { name: "What's new in 0.2.0" });
  expect(screen.getByLabelText('New version available')).toBeTruthy();
  await expectAccessible();

  await user.click(page().getByRole('button', { name: 'Skip this version' }));

  await page().findByText('You skipped this version.');
  expect(page().queryByRole('button', { name: 'Skip this version' })).toBeNull();
  await user.click(page().getByRole('button', { name: 'Install and restart' }));
  await page().findByRole('progressbar');
  await waitFor(() => expect(document.activeElement).toBe(page().getByRole('button', { name: 'Cancel' })));
});

it('shows a toast notification when a new update event arrives', async () => {
  await open({}, ['update-never']);

  await act(() =>
    emit('moonreel://updates/app', {
      state: { kind: 'idle' },
      offer: appOfferFixture,
      answered: true,
    }),
  );

  await screen.findByText('Update available');
});

it('says why a version was not installed, with both ways on', async () => {
  await open({}, ['update-failed']);

  page().getByText(/was not installed\. The downloaded file is not one the project has signed/);
  page().getByRole('button', { name: 'Install and restart' });
  page().getByRole('button', { name: 'Open download page' });
});

it('ends the question when the installation fails before its download', async () => {
  const user = await open(
    {
      updates_install_app: ({ confirmed }) => {
        if (!confirmed) {
          return Promise.reject({
            code: 'updates.app_busy',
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
  await user.click(page().getByRole('button', { name: 'Install and restart' }));
  const dialog = within(await screen.findByRole('dialog', { name: 'Install Moonreel 0.2.0 now?' }));

  await user.click(dialog.getByRole('button', { name: 'Install and restart' }));

  await screen.findByText(/was not installed\. The new version could not be saved/);
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
});

it('offers the version again when the user looks after a failure', async () => {
  const user = await open({}, ['update-failed']);

  await user.click(page().getByRole('button', { name: 'Check now' }));

  await page().findByText('Moonreel 0.2.0 is available.');
});

it('knows nothing of another channel before that has answered', async () => {
  const user = await open({}, ['update']);
  await user.click(page().getByRole('combobox', { name: 'Versions to look for' }));
  await user.click(await screen.findByRole('option', { name: 'Releases' }));

  await page().findByText('Not checked yet');
  expect(page().queryByText('Moonreel 0.2.0 is available.')).toBeNull();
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
      setup: { completed: true, notice_accepted: true },
    }),
  });

  page().getByText('Update it the way you installed it.');
  page().getByRole('button', { name: 'Open download page' });
  expect(page().queryByRole('button', { name: 'Install and restart' })).toBeNull();
});

it('writes which versions to look for', async () => {
  const user = await open();
  await user.click(page().getByRole('switch', { name: 'Check for new versions automatically' }));
  await user.click(page().getByRole('combobox', { name: 'Versions to look for' }));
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
  page().getByText(text);
  expect(page().queryByRole('switch')).toBeNull();
  expect(page().queryByRole('button', { name: 'Check now' })).toBeNull();

  await user.click(page().getByRole('button', { name: 'Open releases' }));

  await waitFor(() => expect(external).toHaveBeenCalledWith({ url: 'https://github.com/paukot/Moonreel/releases' }));
});
