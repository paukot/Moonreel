// SPDX-License-Identifier: GPL-3.0-or-later

/**
 * Takes a row out of its list: it fades, those below it close up, and then `remove` is asked for.
 * What was refused comes back, and the refusal is for the caller to tell. In a grid nothing can
 * close up, so there it only fades.
 */
export async function sendOff(
  row: HTMLElement | null | undefined,
  remove: () => Promise<unknown>,
  { closes = true }: { closes?: boolean } = {},
): Promise<void> {
  // The motion is done by script, since the row would be gone before a transition is over.
  const steps = row ? await leave(row, closes) : [];
  try {
    await remove();
  } catch (error) {
    for (const step of steps) step.cancel();
    throw error;
  }
}

async function leave(row: HTMLElement, closes: boolean): Promise<Animation[]> {
  const theme = getComputedStyle(row);
  const time = (name: string) => Number.parseFloat(theme.getPropertyValue(name)) || 0;
  const slow = time('--duration-base');
  const easing = theme.getPropertyValue('--ease-standard') || 'linear';
  // With reduced motion there is no time for it.
  if (!slow || !('animate' in row)) return [];
  const steps = [row.animate({ opacity: 0 }, { duration: time('--duration-fast'), easing, fill: 'forwards' })];
  await over(steps[0]!);
  if (closes) {
    steps.push(
      row.animate(
        { height: [`${row.offsetHeight}px`, '0px'], overflow: ['hidden', 'hidden'] },
        { duration: slow, easing, fill: 'forwards' },
      ),
    );
    await over(steps[1]!);
  }
  return steps;
}

/** When a step is over, or should be: a window that is not drawn plays none. */
function over(step: Animation): Promise<unknown> {
  const { duration } = step.effect!.getTiming();
  return Promise.race([step.finished, new Promise((resolve) => setTimeout(resolve, Number(duration) * 2))]);
}
