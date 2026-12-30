// SPDX-License-Identifier: GPL-3.0-or-later
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import i18next from 'i18next';
import { beforeAll, expect, it, vi } from 'vitest';
import { expectAccessible } from '../test/axe';
import { EpisodeRow } from './EpisodeRow';

beforeAll(() => i18next.loadNamespaces(['show', 'local']));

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

it('says that it is watched in words and with an icon', async () => {
  render(<EpisodeRow number="7" watched />);

  expect(row().textContent).toContain('Watched');
  expect(row().querySelector('svg')).not.toBeNull();
  await expectAccessible();
});

it('shows how far it was watched', async () => {
  render(<EpisodeRow number="7" facts={['12:04 of 23:40']} progress={0.5} />);

  expect(document.querySelector('[role="progressbar"]')?.getAttribute('aria-valuenow')).toBe('50');
  expect(row().textContent).toContain('12:04 of 23:40');
  await expectAccessible();
});

it('has nothing to press while no file of the episode is here, but can be chosen', async () => {
  const { rerender } = render(<EpisodeRow number="7" title="A letter" roomy absent />);

  expect(screen.queryByRole('button')).toBeNull();
  expect(screen.getByText('Not on this computer')).toBeTruthy();
  await expectAccessible();

  rerender(<EpisodeRow number="7" title="A letter" roomy absent selected={false} />);
  expect(screen.getByRole('checkbox').textContent).toContain('Episode 7');
});
