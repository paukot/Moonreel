// SPDX-License-Identifier: GPL-3.0-or-later
import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { ComponentProps } from 'react';
import { expect, it, vi } from 'vitest';
import { expectAccessible } from '../test/axe';
import { PreviewCard } from './PreviewCard';
import { Preview } from './ui/previewStore';

const TITLE = 'The Lighthouse at Low Tide';
const close = vi.fn();

function draw(props: Partial<ComponentProps<typeof PreviewCard>> = {}) {
  const acts = { onStatus: vi.fn(), onMore: vi.fn(), onOpen: vi.fn(), onPlay: vi.fn() };
  const { onPlay, ...rest } = acts;
  close.mockClear();
  render(
    <Preview value={{ titleId: 'title', close }}>
      <PreviewCard
        title={TITLE}
        facts={['TV', '2026', '24 ep', '★ 8.1']}
        genres={['Drama', 'Mystery']}
        onDisk="4 episodes on disk"
        synopsis="A keeper counts the ships."
        play={{ label: 'Continue Ep 7', onClick: onPlay }}
        status={null}
        {...rest}
        {...props}
      />
    </Preview>,
  );
  return acts;
}
const button = (name: string) => screen.getByRole('button', { name });
const image = () => document.querySelector('img');

it('says what is known of the show, and names the preview by its title', async () => {
  draw();

  for (const text of ['24 ep', '★ 8.1', 'Mystery', '4 episodes on disk', 'A keeper counts the ships.'])
    expect(screen.getByText(text)).toBeTruthy();
  expect(document.getElementById('title')?.textContent).toBe(TITLE);
  await expectAccessible();
});

it.each([
  ['Continue Ep 7', 'onPlay'],
  ['More info', 'onMore'],
  [TITLE, 'onOpen'],
] as const)('closes before it does what "%s" asks', async (name, act) => {
  const user = userEvent.setup();
  const acts = draw();
  acts[act].mockImplementation(() => expect(close).toHaveBeenCalledOnce());

  await user.click(button(name));

  expect(acts[act]).toHaveBeenCalledOnce();
});

it('puts the show on a list with the keyboard alone, and stays', async () => {
  const user = userEvent.setup();
  const { onStatus } = draw({ status: 'watching' });

  await user.tab();
  expect(document.activeElement).toBe(button('Continue Ep 7'));
  await user.tab();
  expect(document.activeElement).toBe(button('Watching'));
  await user.keyboard('{Enter}');
  await user.click(await screen.findByRole('menuitemradio', { name: 'Paused' }));

  expect(onStatus).toHaveBeenCalledExactlyOnceWith('paused');
  expect(close).not.toHaveBeenCalled();
});

it('has no button to play what cannot be played, and invites to a list where it is on none', () => {
  draw({ play: undefined });
  expect(screen.queryByRole('button', { name: 'Continue Ep 7' })).toBeNull();
  expect(button('Add to watchlist')).toBeTruthy();
});

it('takes the poster where there is no wide picture or it fails, and none after that', () => {
  draw({ banner: { src: '/banner.webp' }, poster: { src: '/poster.webp' } });
  expect(image()?.getAttribute('src')).toBe('/banner.webp');

  fireEvent.error(image()!);
  expect(image()?.getAttribute('src')).toBe('/poster.webp');

  fireEvent.error(image()!);
  expect(image()).toBeNull();
});

it('has skeletons for what is not known yet, and nothing for what there is none of', async () => {
  const skeletons = () => document.querySelectorAll('[aria-hidden="true"]').length;
  draw({ facts: undefined, genres: undefined, synopsis: undefined });
  const waiting = skeletons();
  await expectAccessible();
  document.body.replaceChildren();

  draw({ facts: [], genres: [], synopsis: null });
  expect(skeletons()).toBeLessThan(waiting);
});
