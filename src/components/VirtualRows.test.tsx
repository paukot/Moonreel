// SPDX-License-Identifier: GPL-3.0-or-later
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { use } from 'react';
import { afterEach, expect, it, vi } from 'vitest';
import { expectAccessible } from '../test/axe';
import { CardPlace, type CardKind } from './cardRoom';
import { ListSize } from './listSize';
import { VirtualRows } from './VirtualRows';

afterEach(() => vi.restoreAllMocks());

const items = Array.from({ length: 200 }, (_, at) => `Item ${at + 1}`);

/** What the style sheet says of a grid: four posters in 640 pixels, or as many of 148 as fit. */
const styled = () => {
  const rules: Record<string, string> = {
    '--cards': '4',
    '--poster-min': '9.25',
    '--poster-max': '20',
    '--card-gap': '1',
  };
  const read = CSSStyleDeclaration.prototype.getPropertyValue;
  vi.spyOn(CSSStyleDeclaration.prototype, 'getPropertyValue').mockImplementation(function (
    this: CSSStyleDeclaration,
    name,
  ) {
    return rules[name] ?? read.call(this, name);
  });
};

/** Three cards in a row, where there is no style sheet. */
const draw = (cards?: CardKind) =>
  render(
    <ListSize.Provider value={{ width: 640, height: 400 }}>
      <main>
        <VirtualRows label="Items" items={items} keyOf={(item) => item} rowHeight={40} gap={16} cards={cards}>
          {(item) => <button type="button">{item}</button>}
        </VirtualRows>
      </main>
    </ListSize.Provider>,
  );
const drawn = () => within(screen.getByRole('list', { name: 'Items' })).getAllByRole('listitem');

it('draws what is near the view, and tells a screen reader of the whole list', async () => {
  draw();

  expect(drawn().length).toBeLessThan(20);
  expect(drawn()[0].getAttribute('aria-setsize')).toBe('200');
  expect(drawn()[0].getAttribute('aria-posinset')).toBe('1');
  await expectAccessible();
});

it('counts the rows of a grid by its cards', () => {
  draw('poster');

  expect((drawn()[0].parentElement as HTMLElement).children).toHaveLength(3);
  expect(drawn()[3].getAttribute('aria-posinset')).toBe('4');
});

it('guesses the rows of a grid it has not drawn by the card it has drawn', () => {
  // Cards taller than the usual ones, as in the controller size. There is no layout here, so it
  // is said what each element measures.
  styled();
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(640);
  vi.spyOn(Element.prototype, 'clientWidth', 'get').mockReturnValue(640);
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(350);
  // And the room of the scroll area around the list.
  vi.spyOn(Element.prototype, 'clientHeight', 'get').mockReturnValue(400);

  render(
    <main>
      <VirtualRows label="Items" items={items} keyOf={(item) => item} rowHeight={298} cards="poster">
        {(item) => <button type="button">{item}</button>}
      </VirtualRows>
    </main>,
  );

  // 50 rows of four cards, and the gaps between them.
  const list = screen.getByRole('list', { name: 'Items' });
  expect(list.style.height).toBe(`${50 * 350 + 49 * 16}px`);
});

it('does not take its guess for a grid from whichever card happens to be drawn first', () => {
  // Cards of 294, and one of 310 first in its row, as a card with facts on two lines is.
  const height = (element: HTMLElement) => (within(element).queryByText('Item 121') ? 310 : 294);
  styled();
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(640);
  vi.spyOn(Element.prototype, 'clientWidth', 'get').mockReturnValue(640);
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function (this: HTMLElement) {
    return height(this);
  });
  vi.spyOn(Element.prototype, 'clientHeight', 'get').mockReturnValue(400);
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
    const above = this.getAttribute('role') === 'list' ? (this.closest('main')?.scrollTop ?? 0) : 0;
    return { top: -above } as DOMRect;
  });
  render(
    <main>
      <VirtualRows label="Items" items={items} keyOf={(item) => item} rowHeight={294} cards="poster">
        {(item) => <button type="button">{item}</button>}
      </VirtualRows>
    </main>,
  );

  // Back, or a dragged scrollbar: past rows that were never drawn, to where the taller card is
  // the first one drawn.
  fireEvent.scroll(screen.getByRole('main'), { target: { scrollTop: 33 * 310 + 100 } });

  expect(drawn().map((item) => item.textContent)).toContain('Item 121');
  // Still guessed by the usual card, not by the one now drawn first. The taller row itself is
  // left to a ResizeObserver to measure during a scroll, which this document does not have.
  expect(screen.getByRole('list', { name: 'Items' }).style.height).toBe(`${50 * 294 + 49 * 16}px`);
});

it('guesses the rows of a list by those it has drawn, so that a place further down is found', () => {
  // As at a larger text size: every row is taller than was guessed, one in ten by more.
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(640);
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function (this: HTMLElement) {
    return Number(this.dataset.index ?? 0) % 10 === 0 ? 132 : 72;
  });
  vi.spyOn(Element.prototype, 'clientHeight', 'get').mockReturnValue(400);
  // The list begins where its scroll area does, and moves up as that is scrolled.
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
    const above = this.getAttribute('role') === 'list' ? (this.closest('main')?.scrollTop ?? 0) : 0;
    return { top: -above } as DOMRect;
  });

  render(
    <main>
      <VirtualRows
        label="Items"
        items={items}
        keyOf={(item) => item}
        rowHeight={(item) => ((Number(item.slice(5)) - 1) % 10 === 0 ? 84 : 44)}
      >
        {(item) => <button type="button">{item}</button>}
      </VirtualRows>
    </main>,
  );

  const list = screen.getByRole('list', { name: 'Items' });
  expect(list.style.height).toBe(`${20 * 132 + 180 * 72}px`);
  // Back sets the place it left, in pixels: the fifth row of the fifth ten.
  fireEvent.scroll(screen.getByRole('main'), { target: { scrollTop: 4 * (132 + 9 * 72) + 132 + 3 * 72 } });
  expect(drawn().map((item) => item.getAttribute('aria-posinset'))).toContain('45');
});

it('does not have the layout worked out for a scroll', () => {
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(640);
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(40);
  vi.spyOn(Element.prototype, 'clientHeight', 'get').mockReturnValue(400);
  const measured = vi.spyOn(Element.prototype, 'getBoundingClientRect');
  render(
    <main>
      <VirtualRows label="Items" items={items} keyOf={(item) => item} rowHeight={40}>
        {(item) => <button type="button">{item}</button>}
      </VirtualRows>
    </main>,
  );
  measured.mockClear();

  fireEvent.scroll(screen.getByRole('main'), { target: { scrollTop: 4000 } });

  expect(drawn().map((item) => item.textContent)).toContain('Item 101');
  expect(measured).not.toHaveBeenCalled();
});

it('brings a card of a grid that takes the focus into view, and leaves a row of a list to the browser', () => {
  const scrolled = vi.fn();
  Element.prototype.scrollIntoView = scrolled;
  const { unmount } = draw('poster');
  act(() => screen.getByRole('button', { name: 'Item 1' }).focus());
  expect(scrolled).toHaveBeenLastCalledWith({ block: 'nearest', inline: 'nearest' });
  expect(scrolled.mock.contexts.at(-1)).toBe(drawn()[0]);
  unmount();

  scrolled.mockClear();
  draw();
  act(() => screen.getByRole('button', { name: 'Item 1' }).focus());
  expect(scrolled).not.toHaveBeenCalled();
});

it('keeps the focused row while it is scrolled out of view', () => {
  draw();
  const first = screen.getByRole('button', { name: 'Item 1' });
  first.focus();
  const scroller = screen.getByRole('main');

  fireEvent.scroll(scroller, { target: { scrollTop: 5000 } });

  expect(screen.queryByRole('button', { name: 'Item 2' })).toBeNull();
  expect(document.activeElement).toBe(first);
});

it('keeps the focus on a card that moves to another row', () => {
  styled();
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(40);
  vi.spyOn(Element.prototype, 'clientHeight', 'get').mockReturnValue(400);
  const width = vi.spyOn(Element.prototype, 'clientWidth', 'get').mockReturnValue(640);
  const grid = () => (
    <main>
      <VirtualRows label="Items" items={[...items]} keyOf={(item) => item} rowHeight={40} cards="poster">
        {(item) => <button type="button">{item}</button>}
      </VirtualRows>
    </main>
  );
  const { rerender } = render(grid());
  screen.getByRole('button', { name: 'Item 6' }).focus();

  width.mockReturnValue(330);
  rerender(grid());

  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Item 6' }));
  expect((drawn()[0].parentElement as HTMLElement).children).toHaveLength(2);
});

/** Three cards in a row of the items given. */
const gridOf = (shown: readonly string[]) => (
  <ListSize.Provider value={{ width: 640, height: 400 }}>
    <main>
      <VirtualRows label="Items" items={shown} keyOf={(item) => item} rowHeight={40} cards="poster">
        {(item) => <button type="button">{item}</button>}
      </VirtualRows>
    </main>
  </ListSize.Provider>
);
const card = (name: string) => screen.getByRole('button', { name });
const without = (gone: string) => items.filter((item) => item !== gone);

it('keeps the focus on a card that moves up a row because one before it is gone', () => {
  const { rerender } = render(gridOf(items));
  act(() => card('Item 4').focus());

  rerender(gridOf(without('Item 2')));

  expect(document.activeElement).toBe(card('Item 4'));
});

it('gives the focus to the card in the place of a focused one that is gone', () => {
  const { rerender } = render(gridOf(items));
  act(() => card('Item 2').focus());

  rerender(gridOf(without('Item 2')));

  expect(document.activeElement).toBe(card('Item 3'));
});

it('leaves the focus alone once it has left the list', async () => {
  const { rerender } = render(gridOf(items));
  act(() => card('Item 4').focus());
  await act(async () => card('Item 4').blur());

  rerender(gridOf(without('Item 2')));

  expect(document.activeElement).toBe(document.body);
});

it('shares the width of a grid of cards among them, and tells each how wide it is', async () => {
  const Wide = () => <p>{use(CardPlace)?.width}</p>;
  render(
    // Three cards and the two gaps between them.
    <ListSize.Provider value={{ width: 3 * 200 + 2 * 16, height: 400 }}>
      <main>
        <VirtualRows label="Items" items={items} keyOf={(item) => item} rowHeight={300} cards="poster">
          {() => <Wide />}
        </VirtualRows>
      </main>
    </ListSize.Provider>,
  );

  expect((drawn()[0]!.parentElement as HTMLElement).children).toHaveLength(3);
  expect(drawn()[0]!.textContent).toBe('200');
});
