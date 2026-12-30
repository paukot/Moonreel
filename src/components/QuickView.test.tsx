// SPDX-License-Identifier: GPL-3.0-or-later
import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { ComponentProps } from 'react';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../test/axe';
import { QuickView } from './QuickView';

const TITLE = 'The Lighthouse at Low Tide';

function draw(props: Partial<ComponentProps<typeof QuickView>> = {}) {
  const acts = { onOpenChange: vi.fn(), onOpenPage: vi.fn(), onPlay: vi.fn() };
  const { onPlay, ...rest } = acts;
  render(
    <QuickView
      open
      title={TITLE}
      facts={['TV', '2026']}
      genres={['Drama']}
      synopsis="A keeper counts the ships."
      play={{ label: 'Continue Ep 7', onClick: onPlay }}
      list={<button type="button">Watching</button>}
      episodes={{ said: '12 episodes', rows: <p>A letter from the north</p> }}
      {...rest}
      {...props}
    />,
  );
  return acts;
}
const button = (name: string) => screen.getByRole('button', { name });
const image = () => document.querySelector('img');

it('is a dialog of the show, with the focus on what plays it', async () => {
  const user = userEvent.setup();
  const { onPlay, onOpenPage, onOpenChange } = draw();

  expect(screen.getByRole('dialog', { name: TITLE })).toBeTruthy();
  for (const text of ['2026', 'Drama', 'A keeper counts the ships.', '12 episodes', 'A letter from the north'])
    expect(screen.getByText(text)).toBeTruthy();
  await vi.waitFor(() => expect(document.activeElement).toBe(button('Continue Ep 7')));
  await expectAccessible();

  await user.keyboard('{Enter}');
  expect(onPlay).toHaveBeenCalledOnce();
  await user.click(button('Open page'));
  expect(onOpenPage).toHaveBeenCalledOnce();
  await user.keyboard('{Escape}');
  expect(onOpenChange).toHaveBeenCalledWith(false);
});

it('has the page of the show as its main button where there is nothing to play', () => {
  draw({ play: undefined, episodes: undefined });

  expect(screen.queryByText('On disk')).toBeNull();
  expect(button('Open page').className).toContain('bg-accent');
});

it('takes the poster where the wide picture fails, and the plain title after that', () => {
  draw({ banner: { src: '/banner.webp' }, poster: { src: '/poster.webp' } });
  expect(image()?.getAttribute('src')).toBe('/banner.webp');
  fireEvent.error(image()!);
  expect(image()?.getAttribute('src')).toBe('/poster.webp');
  fireEvent.error(image()!);

  expect(image()).toBeNull();
  expect(screen.getByRole('heading', { name: TITLE })).toBeTruthy();
});

it('says why the show could not be read, and keeps what is known of it', async () => {
  const user = userEvent.setup();
  const onRetry = vi.fn();
  const error = { code: 'catalog.network', params: {}, retryable: true, detail: null };
  draw({ facts: undefined, genres: undefined, synopsis: undefined, failed: { error, onRetry } });

  expect(screen.getByText('A letter from the north')).toBeTruthy();
  expect(button('Continue Ep 7')).toBeTruthy();
  await user.click(button('Retry'));
  expect(onRetry).toHaveBeenCalledOnce();
  await expectAccessible();
});

it('is drawn while the show is still read', async () => {
  draw({ facts: undefined, genres: undefined, synopsis: undefined });
  expect(screen.getByText('A letter from the north')).toBeTruthy();
  expect(screen.queryByText('A keeper counts the ships.')).toBeNull();
  await expectAccessible();
});
