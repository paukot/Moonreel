// SPDX-License-Identifier: GPL-3.0-or-later
import { act, fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { useInputModeStore } from '../../nav/inputMode';
import { expectAccessible } from '../../test/axe';
import { WatchTimeline } from './WatchTimeline';

it('shows responsive hover tooltip with timestamp, chapter name, and skip segment label', async () => {
  const onSeek = vi.fn();
  render(
    <WatchTimeline
      position={120}
      duration={1400}
      disabled={false}
      segments={[{ kind: 'op', start: 60, end: 150 }]}
      chapters={[
        { index: 0, title: 'Prologue', time: 0 },
        { index: 1, title: 'Opening Theme', time: 60 },
        { index: 2, title: 'Part A', time: 150 },
      ]}
      onSeek={onSeek}
    />,
  );

  const timeline = screen.getByTestId('watch-timeline');
  vi.spyOn(timeline, 'getBoundingClientRect').mockReturnValue({
    x: 0,
    y: 0,
    left: 0,
    top: 0,
    right: 1000,
    bottom: 24,
    width: 1000,
    height: 24,
    toJSON: () => ({}),
  });

  // Hover at 10% of 1400 s = 140 s (inside Opening Theme chapter and Intro segment).
  fireEvent.pointerEnter(timeline, { clientX: 100 });
  fireEvent.pointerMove(timeline, { clientX: 100 });

  const tooltip = screen.getByTestId('timeline-tooltip');
  expect(tooltip.textContent).toContain('Intro');
  expect(tooltip.textContent).toContain('Opening Theme');
  expect(tooltip.textContent).toContain('2:20');

  // Hover at 50% of 1400 s = 700 s (Part A, outside any skip segment).
  fireEvent.pointerMove(timeline, { clientX: 500 });
  expect(tooltip.textContent).not.toContain('Intro');
  expect(tooltip.textContent).toContain('Part A');
  expect(tooltip.textContent).toContain('11:40');

  // Leaving hides the tooltip.
  fireEvent.pointerLeave(timeline);
  expect(screen.queryByTestId('timeline-tooltip')).toBeNull();

  await expectAccessible();
});

it('draws the focus ring for the keyboard and a controller, not after a click', () => {
  render(
    <WatchTimeline position={120} duration={1400} disabled={false} segments={[]} chapters={[]} onSeek={vi.fn()} />,
  );
  const ring = 'group-focus-within/timeline:ring-2';
  const track = screen.getByTestId('timeline-track');
  const use = (mode: 'pointer' | 'keyboard' | 'controller') => act(() => useInputModeStore.getState().setMode(mode));

  use('keyboard');
  expect(track.classList).toContain(ring);
  use('controller');
  expect(track.classList).toContain(ring);
  use('pointer');
  expect(track.classList).not.toContain(ring);
});
