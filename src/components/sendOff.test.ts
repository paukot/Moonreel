// SPDX-License-Identifier: GPL-3.0-or-later
import { afterEach, expect, it, vi } from 'vitest';
import { sendOff } from './sendOff';

/** jsdom has no animations: each is over at once here. */
function row(duration = '180ms') {
  const element = document.createElement('li');
  element.style.setProperty('--duration-base', duration);
  element.style.setProperty('--duration-fast', duration);
  const cancel = vi.fn();
  const animate = vi.fn(
    () =>
      ({
        finished: Promise.resolve(),
        cancel,
        effect: { getTiming: () => ({ duration: 180 }) },
      }) as unknown as Animation,
  );
  element.animate = animate;
  document.body.append(element);
  return { element, animate, cancel };
}

afterEach(() => document.body.replaceChildren());

it('fades the row and closes the gap before it asks for the removal', async () => {
  const { element, animate, cancel } = row();
  const remove = vi.fn(() => Promise.resolve());
  await sendOff(element, remove);
  expect(animate).toHaveBeenCalledTimes(2);
  expect(remove.mock.invocationCallOrder[0]).toBeGreaterThan(animate.mock.invocationCallOrder[1]!);
  expect(cancel).not.toHaveBeenCalled();
});

it('brings back a row whose removal was refused, and leaves the refusal to the caller', async () => {
  const { element, cancel } = row();
  await expect(sendOff(element, () => Promise.reject(new Error('refused')))).rejects.toThrow('refused');
  expect(cancel).toHaveBeenCalledTimes(2);
});

it('only fades in a grid, and does nothing but remove with reduced motion', async () => {
  const grid = row();
  await sendOff(grid.element, () => Promise.resolve(), { closes: false });
  expect(grid.animate).toHaveBeenCalledTimes(1);

  const reduced = row('0ms');
  const remove = vi.fn(() => Promise.resolve());
  await sendOff(reduced.element, remove);
  expect(reduced.animate).not.toHaveBeenCalled();
  expect(remove).toHaveBeenCalledTimes(1);
});
