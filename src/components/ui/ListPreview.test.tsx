// SPDX-License-Identifier: GPL-3.0-or-later
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { use } from 'react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { expectAccessible } from '../../test/axe';
import { ListPreview } from './ListPreview';
import { hasPreviews, Preview } from './previewStore';

const root = document.documentElement;
const DELAY = 600;

beforeEach(() => {
  vi.useFakeTimers();
  root.style.setProperty('--delay-preview', `${DELAY}ms`);
});
afterEach(() => {
  root.removeAttribute('style');
  delete root.dataset.input;
  window.innerWidth = 1024;
});

function Held({ name, act: press }: { name: string; act: () => void }) {
  const { titleId, close } = use(Preview);
  return (
    <>
      <p id={titleId}>About {name}</p>
      <button
        type="button"
        onClick={() => {
          close();
          press();
        }}
      >
        Play {name}
      </button>
    </>
  );
}

const pressed = vi.fn();
const quickView = vi.fn();
afterEach(() => vi.clearAllMocks());

const list = (names: readonly string[]) => (
  <ListPreview
    items={names}
    keyOf={(name) => name}
    preview={(name) => <Held name={name} act={() => pressed(name)} />}
    onQuickView={quickView}
  >
    <div role="list">
      {names.map((name, at) => (
        <div key={name} aria-posinset={at + 1} role="listitem">
          <button type="button">{name}</button>
        </div>
      ))}
    </div>
  </ListPreview>
);
const page = (
  <>
    {list(['One', 'Two'])}
    {list(['Three'])}
  </>
);

const card = (name: string) => screen.getByRole('button', { name });
const preview = () => screen.queryByRole('dialog');
let under: HTMLElement | undefined;
/** The pointer comes to a card, and stays for so long. */
function rest(name: string, time = DELAY, movementX = 1) {
  if (under?.isConnected) fireEvent.pointerOut(under, { relatedTarget: card(name) });
  under = card(name);
  fireEvent.pointerOver(under);
  fireEvent.pointerMove(card(name), { movementX });
  wait(time);
}
function wait(time: number) {
  act(() => {
    vi.advanceTimersByTime(time);
  });
}

it('opens for a card the pointer rests on, and takes no focus', async () => {
  render(page);

  rest('One', DELAY - 1);
  expect(preview()).toBeNull();
  wait(1);

  expect(screen.getByRole('dialog', { name: 'About One' })).toBeTruthy();
  expect(document.activeElement).toBe(document.body);
  vi.useRealTimers();
  await expectAccessible();
});

it('does not open for a card that the page moved under the pointer', () => {
  render(page);
  rest('One', DELAY, 0);
  expect(preview()).toBeNull();
});

it('opens for none of the cards the pointer only passes', () => {
  render(page);
  for (const name of ['One', 'Two', 'Three', 'Two']) rest(name, DELAY / 2);
  expect(preview()).toBeNull();
});

it('is one for the whole page', () => {
  render(page);
  rest('One');
  rest('Three');

  expect(screen.getAllByRole('dialog')).toHaveLength(1);
  expect(screen.getByRole('dialog', { name: 'About Three' })).toBeTruthy();
});

it('stays while the pointer is in it, and goes when that leaves', () => {
  render(page);
  rest('One');

  fireEvent.pointerOver(screen.getByText('About One'));
  wait(DELAY);
  expect(preview()).not.toBeNull();

  fireEvent.pointerOver(document.body);
  wait(DELAY);
  expect(preview()).toBeNull();
});

it.each([
  ['a scroll of the page', () => fireEvent.scroll(document)],
  ['the wheel over it', () => fireEvent.wheel(screen.getByText('About One'))],
  ['Escape', () => fireEvent.keyDown(document.body, { key: 'Escape' })],
  ['a key meant for the page', () => fireEvent.keyDown(document.body, { key: 'k' })],
])('goes with %s, and does not come back to a pointer that rests', (_, leave) => {
  render(page);
  rest('One');
  expect(preview()).not.toBeNull();

  leave();
  wait(DELAY * 3);

  expect(preview()).toBeNull();
});

it('does not open for a card that was pressed', () => {
  render(page);
  rest('One', DELAY / 2);
  fireEvent.pointerDown(card('One'));
  wait(DELAY);
  expect(preview()).toBeNull();
});

it('opens at once for its key, with the focus in it, and gives that back on Escape', async () => {
  vi.useRealTimers();
  const user = userEvent.setup();
  render(page);
  act(() => card('Two').focus());

  await user.keyboard('i');
  await waitFor(() => expect(document.activeElement).toBe(card('Play Two')));

  await user.keyboard('{Escape}');
  await waitFor(() => expect(preview()).toBeNull());
  expect(document.activeElement).toBe(card('Two'));
});

it('leaves the key to the system where another is held with it', () => {
  render(page);
  fireEvent.keyDown(card('One'), { key: 'i', ctrlKey: true });
  wait(100);
  expect(preview()).toBeNull();
});

it('makes way for what a press in it does', () => {
  render(page);
  rest('One');

  fireEvent.click(card('Play One'));
  wait(DELAY);

  expect(pressed).toHaveBeenCalledExactlyOnceWith('One');
  expect(preview()).toBeNull();
});

it('hands a right click on to the card it covers', () => {
  render(page);
  const asked = vi.fn((event: Event) => event.preventDefault());
  card('One').addEventListener('contextmenu', asked);
  rest('One');

  fireEvent.contextMenu(screen.getByText('About One'));

  expect(asked).toHaveBeenCalledOnce();
});

it('goes with its card', () => {
  const { rerender } = render(list(['One', 'Two']));
  rest('One');

  rerender(list(['Two']));
  wait(DELAY);

  expect(preview()).toBeNull();
});

it.each([
  ['in controller mode', () => (root.dataset.input = 'controller')],
  ['in the narrowest layout', () => (window.innerWidth = 800)],
])('is none %s, where its key asks for the quick view', (_, make) => {
  make();
  render(page);
  expect(hasPreviews()).toBe(false);

  rest('One');
  expect(preview()).toBeNull();

  fireEvent.keyDown(card('One'), { key: 'i' });
  expect(quickView).toHaveBeenCalledExactlyOnceWith('One');
});
