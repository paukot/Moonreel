// SPDX-License-Identifier: GPL-3.0-or-later

/**
 * The look of a switch with a few choices, whether they are radios or tabs. Which one is chosen
 * is for each to add, after its own state attribute.
 */
export const segment = {
  // One line is as high as any control, outline included, and the corner is half of that. So it
  // is a pill at every text size, and choices that wrap do not stick out of it as they would of
  // a full one.
  track:
    'flex min-h-9 w-fit max-w-full flex-wrap rounded-[calc(var(--spacing)*4.5)] border border-control-border bg-surface-1 controller:min-h-12 controller:rounded-[calc(var(--spacing)*6)]',
  // Half a step less than the track, which is the room its outline takes.
  choice:
    'inline-flex min-h-8.5 items-center justify-center rounded-full px-4 text-center text-label wrap-anywhere text-text-secondary select-none hover:bg-surface-3 hover:text-text controller:min-h-11.5',
};
