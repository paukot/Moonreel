// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import i18next from 'i18next';
import { beforeAll, expect, it, vi } from 'vitest';
import { expectAccessible } from '../test/axe';
import { EpisodeRow } from './EpisodeRow';

beforeAll(() => i18next.loadNamespaces('show'));

const row = () => screen.getByRole('button');

it('is one button over the whole row', async () => {
  const onClick = vi.fn();
  const user = userEvent.setup();
  render(<EpisodeRow number="12.5" title="A letter" onClick={onClick} />);

  await user.tab();
  await user.keyboard('{Enter}');

  expect(onClick).toHaveBeenCalledOnce();
  expect(row().textContent).toContain('Episode 12.5');
  await expectAccessible();
});

it.each([
  ['watched', { watched: true }, 'Watched'],
  ['downloading', { download: 'downloading' as const }, 'Downloading'],
  ['downloaded', { download: 'downloaded' as const }, 'Downloaded'],
])('says that it is %s in words and with an icon', async (_, props, word) => {
  render(<EpisodeRow number="7" {...props} />);

  expect(row().textContent).toContain(word);
  expect(row().querySelector('svg')).not.toBeNull();
  await expectAccessible();
});

it('shows how far it was watched', async () => {
  render(<EpisodeRow number="7" facts="12:04 of 23:40" progress={0.5} />);

  expect(document.querySelector('[role="progressbar"]')?.getAttribute('aria-valuenow')).toBe('50');
  expect(row().textContent).toContain('12:04 of 23:40');
  await expectAccessible();
});
