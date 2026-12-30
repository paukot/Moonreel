// SPDX-License-Identifier: GPL-3.0-or-later
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { use } from 'react';
import { createMemoryRouter } from 'react-router';
import { RouterProvider } from 'react-router/dom';
import { beforeEach, expect, it } from 'vitest';
import { expectAccessible } from '../test/axe';
import { CardPlace } from './cardRoom';
import { ListSize } from './listSize';
import { PagedRail } from './PagedRail';

const items = Array.from({ length: 30 }, (_, at) => `Show ${at + 1}`);
/** Room for three cards of 160, their gaps and a part of the fourth. */
const ROOM = 3 * (160 + 16) + 0.35 * 160;
const STEP = 160 + 16;

// jsdom scrolls nothing and has neither call.
beforeEach(() => {
  Element.prototype.scrollIntoView = () => {};
  Element.prototype.scrollTo = function (this: Element, to: ScrollToOptions) {
    fireEvent.scroll(this, { target: { scrollLeft: to.left } });
  } as typeof Element.prototype.scrollTo;
});

function Card({ name }: { name: string }) {
  return (
    <button type="button" tabIndex={use(CardPlace)?.tabIndex}>
      {name}
    </button>
  );
}

const rail = (shown: readonly string[] | undefined, empty?: string) => (
  <ListSize.Provider value={{ width: ROOM, height: 400 }}>
    <PagedRail id="shows" title="Shows" to="/shows" items={shown} keyOf={(item) => item} empty={empty}>
      {(item) => <Card name={item} />}
    </PagedRail>
    <button type="button">After</button>
  </ListSize.Provider>
);

function draw(shown: readonly string[] | 'waiting' = items, empty?: string) {
  const router = createMemoryRouter([
    { path: '/', element: rail(shown === 'waiting' ? undefined : shown, empty) },
    { path: '/other', element: <p>Elsewhere</p> },
  ]);
  render(<RouterProvider router={router} />);
  return router;
}

const list = () => screen.getByRole('list', { name: 'Shows' });
const scroller = () => list().parentElement!.parentElement as HTMLElement;
/** The first card in the view, counted from one. */
const first = () => scroller().scrollLeft / STEP + 1;
const drawn = () =>
  within(list())
    .getAllByRole('listitem')
    .map((item) => Number(item.getAttribute('aria-posinset')));
const card = (at: number) => screen.getByRole('button', { name: `Show ${at}` });
const arrow = (name: string) => screen.queryByRole('button', { name });
const marks = () => document.querySelector<HTMLElement>('[data-page]');
const focused = () => document.activeElement?.textContent;

it('shares its room among whole cards and a part of the next, and draws what is near the view', async () => {
  draw();

  const [one] = within(list()).getAllByRole('listitem');
  expect(parseFloat(one!.style.width)).toBeCloseTo(160);
  expect(drawn().length).toBeLessThan(12);
  expect(marks()?.children).toHaveLength(10);
  await expectAccessible();
});

it('moves by pages of whole cards, to a last one that is whole too', async () => {
  const user = userEvent.setup();
  draw();
  expect(arrow('Scroll back')).toBeNull();

  await user.click(arrow('Scroll forward')!);
  expect(first()).toBeCloseTo(4);
  expect(marks()?.dataset.page).toBe('1');

  for (let page = 2; page < 10; page += 1) await user.click(arrow('Scroll forward')!);
  expect(first()).toBeCloseTo(28);
  expect(marks()?.dataset.page).toBe('9');
  expect(arrow('Scroll forward')).toBeNull();

  await user.click(arrow('Scroll back')!);
  expect(first()).toBeCloseTo(25);
});

it('is one stop for the Tab key, and keys move along it', async () => {
  const user = userEvent.setup();
  draw();

  await user.tab();
  expect(focused()).toBe('Shows');
  await user.tab();
  expect(focused()).toBe('Show 1');

  await user.keyboard('{ArrowLeft}{ArrowRight}{ArrowRight}');
  expect(focused()).toBe('Show 3');
  expect(first()).toBeCloseTo(1);
  // Only as far as shows the card whole.
  await user.keyboard('{ArrowRight}');
  expect(first()).toBeCloseTo(2);

  await user.keyboard('{End}');
  expect(focused()).toBe('Show 30');
  expect(first()).toBeCloseTo(28);
  await user.keyboard('{ArrowRight}');
  expect(focused()).toBe('Show 30');

  await user.tab();
  expect(focused()).toBe('After');
  await user.tab({ shift: true });
  expect(focused()).toBe('Show 30');

  await user.keyboard('{Home}');
  expect(focused()).toBe('Show 1');
  expect(first()).toBeCloseTo(1);
});

it('leaves the keys to the system where another is held with them', async () => {
  const user = userEvent.setup();
  draw();
  act(() => card(1).focus());

  await user.keyboard('{Alt>}{ArrowRight}{/Alt}{Control>}{End}{/Control}');

  expect(focused()).toBe('Show 1');
});

it('keeps the focused card while it is scrolled out of view', () => {
  draw();
  act(() => card(1).focus());

  fireEvent.scroll(scroller(), { target: { scrollLeft: 12 * STEP } });

  expect(drawn()).not.toContain(2);
  expect(focused()).toBe('Show 1');
});

it('gives the Tab key to the first card in the view until one has had the focus', async () => {
  const user = userEvent.setup();
  draw();
  fireEvent.scroll(scroller(), { target: { scrollLeft: 6 * STEP } });

  await user.tab();
  await user.tab();

  expect(focused()).toBe('Show 7');
});

it('stands where it was left, with the same card, when it is gone back to', async () => {
  const router = draw();
  act(() => card(2).focus());
  fireEvent.scroll(scroller(), { target: { scrollLeft: 9 * STEP } });

  await act(() => router.navigate('/other'));
  await act(() => router.navigate(-1));

  expect(drawn()).toContain(10);
  expect(card(2).tabIndex).toBe(0);
});

it('takes no focus to an arrow that is pressed, which may be gone a moment later', async () => {
  const user = userEvent.setup();
  draw();
  act(() => card(1).focus());

  await user.click(arrow('Scroll forward')!);

  expect(focused()).toBe('Show 1');
  expect(arrow('Scroll back')!.tabIndex).toBe(-1);
});

it('has no marks for a single page, nor for more than can be told apart', () => {
  draw(items.slice(0, 3));
  expect(marks()).toBeNull();
  expect(arrow('Scroll forward')).toBeNull();
});

it('leaves out the marks of a long row', () => {
  draw([...items, ...items.map((item) => `${item} again`)]);
  expect(marks()).toBeNull();
  expect(arrow('Scroll forward')).not.toBeNull();
});

it('has skeletons of its cards until they are known', async () => {
  draw('waiting');

  expect(screen.getByRole('heading', { name: 'Shows' })).toBeTruthy();
  expect(screen.queryByRole('list')).toBeNull();
  // Three whole ones and a part of the next.
  expect(document.querySelectorAll('section [aria-hidden="true"].overflow-hidden > *')).toHaveLength(4);
  await expectAccessible();
});

it('says that there is nothing in it', async () => {
  draw([], 'Nothing airs today.');
  expect(screen.getByText('Nothing airs today.')).toBeTruthy();
  await expectAccessible();
});
