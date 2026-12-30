// SPDX-License-Identifier: GPL-3.0-or-later
import { afterEach, describe, expect, it, vi } from 'vitest';
import { layOut } from '../test/layout';
import {
  findNextFocusable,
  moveSpatialFocus,
  switchToPlayer,
  type Direction,
  type Rect,
  type SpatialCandidate,
} from './spatial';

const box = (left: number, top: number, width = 100, height = 100): Rect => ({
  left,
  top,
  right: left + width,
  bottom: top + height,
  width,
  height,
});

describe('findNextFocusable', () => {
  const grid: SpatialCandidate<string>[] = [
    { item: 'a1', rect: box(0, 0) },
    { item: 'a2', rect: box(120, 0) },
    { item: 'a3', rect: box(240, 0) },
    { item: 'b1', rect: box(0, 120) },
    { item: 'b2', rect: box(120, 120) },
    { item: 'b3', rect: box(240, 120) },
  ];

  it('moves in all four directions on a poster grid', () => {
    const center = grid[4]!;
    const others = grid.filter((c) => c !== center);

    expect(findNextFocusable(center.rect, others, 'up')?.item).toBe('a2');
    expect(findNextFocusable(center.rect, others, 'left')?.item).toBe('b1');
    expect(findNextFocusable(center.rect, others, 'right')?.item).toBe('b3');
    expect(findNextFocusable(center.rect, others, 'down')).toBeNull();
  });

  it('prefers overlapping cross-axis alignment over a closer diagonal element', () => {
    const current = box(0, 0, 100, 100);
    const aligned = { item: 'aligned', rect: box(0, 180, 100, 100) };
    const diagonal = { item: 'diagonal', rect: box(150, 120, 100, 100) };

    expect(findNextFocusable(current, [diagonal, aligned], 'down')?.item).toBe('aligned');
  });

  it('breaks equal scores by earlier DOM order', () => {
    const current = box(100, 0, 100, 100);
    const first = { item: 'first', rect: box(0, 120, 100, 100) };
    const second = { item: 'second', rect: box(200, 120, 100, 100) };

    expect(findNextFocusable(current, [first, second], 'down')?.item).toBe('first');
  });

  it('ignores zero-sized hidden candidates and does not wrap around', () => {
    const current = box(0, 0, 100, 100);
    const hidden = { item: 'hidden', rect: box(120, 0, 0, 0) };

    expect(findNextFocusable(current, [hidden], 'right')).toBeNull();
    expect(findNextFocusable(current, grid, 'up')).toBeNull();
  });
});

describe('findNextFocusable on the layouts of 1280×800', () => {
  const at = (rows: [string, Rect][]) => rows.map(([item, rect]) => ({ item, rect }));

  it('jumps over nothing on its way down', () => {
    // Settings: a switch at the end of its line, above a select that begins below its left.
    const next = at([
      ['button', box(360, 260, 120, 48)],
      ['far', box(1100, 420, 120, 48)],
    ]);

    expect(findNextFocusable(box(1100, 180, 120, 48), next, 'down')?.item).toBe('button');
  });

  it('keeps to the line for Left and Right', () => {
    const next = at([['below', box(200, 140, 96, 48)]]);

    expect(findNextFocusable(box(72, 4, 97, 48), next, 'right')).toBeNull();
  });

  it('passes by the title of a row, unless it comes straight at it', () => {
    const title = { item: 'title', rect: box(32, 613, 159, 48), passed: true };
    const card = { item: 'card', rect: box(500, 680, 183, 363) };

    expect(findNextFocusable(box(500, 226, 183, 361), [title, card], 'down')?.item).toBe('card');
    expect(findNextFocusable(box(32, 226, 183, 361), [title, card], 'down')?.item).toBe('title');
  });
});

describe('moveSpatialFocus', () => {
  const page = (html: string) => {
    document.body.innerHTML = html;
    layOut();
  };
  const go = (...directions: Direction[]) => {
    for (const direction of directions) moveSpatialFocus(direction);
    return document.activeElement?.id;
  };
  const focus = (id: string) => document.getElementById(id)!.focus();

  afterEach(() => {
    vi.restoreAllMocks();
    document.body.innerHTML = '';
    delete document.documentElement.dataset.motion;
  });

  const HOME = `
    <nav data-nav-group data-box="0 0 1280 56"><a id="home" href="#" data-box="72 4 97 48">Home</a><a id="library" href="#" data-box="173 4 130 48">Library</a></nav>
    <main style="scroll-padding-top: 56px" data-box="0 0 1280 750">
      <div data-nav-group="row" data-box="32 368 700 48">
        <button id="play" data-box="32 368 230 48"></button><button id="info" data-box="270 368 130 48"></button>
      </div>
      <div data-nav-group="row" data-nav-roving data-box="32 504 1200 238">
        <button id="a1" data-box="32 504 275 238"></button>
        <button id="a2" tabindex="-1" data-box="320 504 275 238"></button>
        <button id="a3" tabindex="-1" data-box="608 504 275 238"></button>
      </div>
    </main>`;

  it('starts at the first control of the screen, not at the bar', () => {
    page(HOME);

    expect(go('down')).toBe('play');
  });

  it('moves between groups with Up and Down and inside one with Left and Right', () => {
    page(HOME);
    focus('play');

    expect(go('right')).toBe('info');
    expect(go('down')).toBe('a1');
    expect(go('right', 'right')).toBe('a3');
    expect(go('right')).toBe('a3');
  });

  it('comes back to where a group was left', () => {
    page(HOME);
    focus('info');

    expect(go('down', 'up')).toBe('info');
    expect(go('up', 'down')).toBe('info');
  });

  it('enters a tab list at the tab that is open', () => {
    page(`<button id="top" data-box="0 0 300 48"></button>
      <div role="tablist" data-box="0 60 300 48">
        <button role="tab" id="one" tabindex="-1" data-box="0 60 100 48"></button>
        <button role="tab" id="two" tabindex="0" data-box="120 60 100 48"></button>
      </div>`);
    focus('top');

    expect(go('down')).toBe('two');
    expect(go('left')).toBe('one');
  });

  it('stays in the topmost layer', () => {
    page(`${HOME}<div role="dialog" data-open><button id="close" data-box="600 300 100 48"></button></div>`);
    focus('play');

    expect(go('down')).toBe('close');
    expect(go('down', 'left', 'up')).toBe('close');
  });

  it('scrolls the text above a button at the foot of a dialog', () => {
    page(`<div role="dialog" data-open>
      <div id="text" style="overflow-y: auto" data-box="0 0 400 200"></div>
      <button id="close" data-box="300 210 100 48"></button></div>`);
    const text = document.getElementById('text')!;
    Object.defineProperties(text, { scrollHeight: { value: 900 }, clientHeight: { value: 200 } });
    text.scrollBy = vi.fn();
    focus('close');

    expect(moveSpatialFocus('down')).toBe(true);
    expect(text.scrollBy).toHaveBeenCalledWith({ top: 100, behavior: 'smooth' });

    document.documentElement.dataset.motion = 'reduced';
    moveSpatialFocus('down');
    expect(text.scrollBy).toHaveBeenLastCalledWith({ top: 100, behavior: 'auto' });
  });

  it('nudges what is at an edge, unless the direction is held or motion is reduced', () => {
    page(HOME);
    const last = document.getElementById('a3')!;
    last.animate = vi.fn();
    last.focus();

    expect(moveSpatialFocus('right')).toBe(false);
    expect(last.animate).toHaveBeenCalledOnce();

    moveSpatialFocus('right', { repeat: true });
    document.documentElement.dataset.motion = 'reduced';
    moveSpatialFocus('right');
    expect(last.animate).toHaveBeenCalledOnce();
  });

  it('measures every control once', () => {
    page(HOME);
    focus('play');
    const measured = vi.mocked(Element.prototype.getBoundingClientRect);
    measured.mockClear();

    moveSpatialFocus('down');

    const cards = measured.mock.contexts.filter((one) => (one as Element).id === 'a3');
    expect(cards).toHaveLength(1);
  });

  it('goes to the player and back to the place on the screen', () => {
    page(`${HOME}<div data-nav-player><button id="pause" data-box="600 700 48 48"></button></div>`);
    focus('a2');

    switchToPlayer();
    expect(document.activeElement?.id).toBe('pause');

    switchToPlayer();
    expect(document.activeElement?.id).toBe('a2');
  });
});
